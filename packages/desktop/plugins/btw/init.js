// Desktop's built-in BTW plugin (`packages/gui-plugins/src/btw`): `/btw <question>` asks the
// session's model a side question (`POST /api/session/:id/generate`), without adding to the
// conversation, and shows it in a tab of its own. Each tab is a side chat: the question as a
// prompt, Working while it runs, the answer as a reply, and a composer for follow-up questions.
// Each tab's chat is kept in the session's store until the tab closes.
//
// Quotes inside an answer use the host's quote toolbar, comment editor and cards through the
// `PanelQuotes` service, so they behave like main-chat quotes while staying local to this tab.

const plugin = require("@opencode/plugin");
const machine = require("./machine");

let _panel = null;
function getPanel() {
    return _panel || (_panel = require("./panel"));
}

const INSTRUCTIONS =
    "The user is asking a quick side question about the conversation so far. Answer directly and concisely in markdown from what you already know. Do not call any tools and do not take any actions.";

module.exports = plugin.defineWindow((ctx) => {
    const I18n = ctx.GetService("I18n");
    const Sessions = ctx.GetService("Sessions");
    const Server = ctx.GetService("Server");
    const Layout = ctx.GetService("Layout");
    const System = ctx.GetService("System");
    const Toast = ctx.GetService("Toast");
    const Store = ctx.GetService("Store");
    const PanelQuotes = ctx.GetService("PanelQuotes");
    const chats = Store.SessionValue("chats", { chats: [] });
    const draftsStore = Store.SessionValue("drafts", { drafts: {} });
    const quotesStore = Store.SessionValue("quotes", { quotes: {} });
    const state = machine.new();
    // Window-half redraw signal: bumps only this plugin half's epoch without invalidating unrelated plugins.
    const changed = ctx.CreateSignal();
    function refresh() {
        changed.Fire();
    }
    // Ids handed out by this window, so two asks in one millisecond differ.
    let counter = 0;

    // One composer editor shared by every side-chat tab; each tab keeps its own draft while
    // another is focused.
    const editor = ctx.CreateEditor("");
    const drafts = {};
    let activeDraft = null;
    let activeInfo = null;
    // Panel quote targets this window registered, keyed by target: `{ session, id, busy }`.
    const targets = {};
    // Last persisted quote-list signature per target, so store writes happen only on changes.
    const persistedQuotes = {};

    function draftKey(session, id) {
        return `${session}\n${id}`;
    }

    function targetKey(session, id) {
        return `btw:${session}:${id}`;
    }

    function storeMap(store, session, field) {
        const value = store.Get(session);
        return value && typeof value === "object" && value[field] && typeof value[field] === "object"
            ? value[field]
            : {};
    }

    function loadPersistedQuotes(session, id) {
        const list = storeMap(quotesStore, session, "quotes")[id];
        return Array.isArray(list)
            ? list
                  .map((q) => ({ text: String((q && q.text) || ""), comment: String((q && q.comment) || "") }))
                  .filter((q) => q.text.trim() !== "")
            : [];
    }

    function savePersistedQuotes(session, id, list) {
        const map = { ...storeMap(quotesStore, session, "quotes") };
        if (list.length === 0) {
            delete map[id];
        } else {
            map[id] = list.map((q) => ({ text: String(q.text || ""), comment: String(q.comment || "") }));
        }
        quotesStore.Set(session, { quotes: map });
    }

    function persistQuotes(session, id, list) {
        const target = targetKey(session, id);
        const info = targets[target];
        const normalized = (list || [])
            .map((q) => ({ text: String((q && q.text) || ""), comment: String((q && q.comment) || "") }))
            .filter((q) => q.text.trim() !== "");
        if (info != null && info.hydrating) {
            // A restore queued for this target hasn't landed yet; an empty host list is not a
            // deletion and must not wipe the persisted quotes.
            if (normalized.length === 0) {
                return;
            }
            info.hydrating = false;
        }
        const signature = JSON.stringify(normalized);
        if (persistedQuotes[target] === signature) {
            return;
        }
        persistedQuotes[target] = signature;
        savePersistedQuotes(session, id, normalized);
    }

    function loadPersistedDraft(session, id) {
        const text = storeMap(draftsStore, session, "drafts")[id];
        return typeof text === "string" ? text : "";
    }

    function savePersistedDraft(session, id, text) {
        const map = { ...storeMap(draftsStore, session, "drafts") };
        if (text === "") {
            delete map[id];
        } else {
            map[id] = text;
        }
        draftsStore.Set(session, { drafts: map });
    }

    function registerTarget(session, id) {
        const target = targetKey(session, id);
        if (targets[target] == null) {
            const persisted = loadPersistedQuotes(session, id);
            persistedQuotes[target] = JSON.stringify(persisted);
            targets[target] = { session, id, busy: false, hydrating: false };
            const key = draftKey(session, id);
            if (!(key in drafts)) {
                const saved = loadPersistedDraft(session, id);
                if (saved !== "") {
                    drafts[key] = saved;
                }
            }
            PanelQuotes.Register(target, session, "main", id);
            if (persisted.length > 0) {
                const current = PanelQuotes.List(target) || [];
                if (current.length === 0) {
                    targets[target].hydrating = true;
                    PanelQuotes.Restore(target, persisted);
                }
            }
        }
        return target;
    }

    function unregisterTarget(session, id) {
        const target = targetKey(session, id);
        delete targets[target];
        delete persistedQuotes[target];
        PanelQuotes.Remove(target);
    }

    function saveQuotesForTarget(target) {
        const info = targets[target];
        if (info == null) {
            return;
        }
        const list = PanelQuotes.List(target) || [];
        if (info.hydrating) {
            if (list.length === 0) {
                return;
            }
            info.hydrating = false;
        }
        persistQuotes(info.session, info.id, list);
    }

    function setBusy(session, id, busy) {
        const target = targetKey(session, id);
        const info = targets[target];
        if (info == null) {
            return;
        }
        if (info.busy === busy) {
            return;
        }
        info.busy = busy;
        PanelQuotes.SetBusy(target, busy);
    }

    function activate(session, id) {
        const key = draftKey(session, id);
        if (activeDraft != null && activeDraft !== key) {
            drafts[activeDraft] = editor.Text();
            if (activeInfo != null) {
                savePersistedDraft(activeInfo.session, activeInfo.id, drafts[activeDraft]);
            }
        }
        if (!(key in drafts)) {
            const saved = loadPersistedDraft(session, id);
            drafts[key] = saved;
        }
        activeDraft = key;
        activeInfo = { session, id };
        editor.SetText(drafts[key] ?? "");
    }

    editor.Changed.Connect((text) => {
        if (activeDraft != null) {
            drafts[activeDraft] = text;
        }
        if (activeInfo != null) {
            savePersistedDraft(activeInfo.session, activeInfo.id, text);
        }
    });

    function quoteBlock(text) {
        return (text || "")
            .split("\n")
            .map((line) => (line === "" ? ">" : `> ${line}`))
            .join("\n");
    }

    function quotePrompt(quote) {
        const block = quoteBlock(quote.text);
        const comment = (quote.comment || "").trim();
        return comment === "" ? block : `${block}\n\n${comment}`;
    }

    function buildQuestion(text, quotes) {
        const parts = [];
        if (text !== "") {
            parts.push(text);
        }
        for (const quote of quotes || []) {
            parts.push(quotePrompt(quote));
        }
        return parts.join("\n\n");
    }

    function sessionChoice(sessionId) {
        const s = Sessions.Get(sessionId);
        if (s == null || s.id === "") {
            return [null, null];
        }
        const model =
            s.modelId && s.modelId !== ""
                ? { providerID: s.providerId || "", id: s.modelId, variant: s.variant }
                : null;
        return [s.agent, model];
    }

    function sidePrompt(turns) {
        const history = [];
        for (let i = 0; i + 1 < turns.length; i++) {
            const turn = turns[i];
            if (turn.answer != null && turn.answer !== "") {
                history.push(`User: ${turn.question}\n\nAssistant: ${turn.answer}`);
            }
        }
        const last = turns[turns.length - 1];
        const question = last ? last.question : "";
        if (history.length === 0) {
            return `${INSTRUCTIONS}\n\n${question}`;
        }
        return `${INSTRUCTIONS}\n\nEarlier in this side conversation:\n\n${history.join("\n\n---\n\n")}\n\nUser: ${question}`;
    }

    function saved(session) {
        const v = chats.Get(session);
        return v && typeof v === "object" && Array.isArray(v.chats) ? v.chats : [];
    }

    function update(session, f) {
        const list = [...saved(session)];
        f(list);
        chats.Set(session, { chats: list });
    }

    // Tabs whose answer or failure arrived while they were open but not shown (`model.ts`'s
    // `unread`), by `${session}\n${tab id}`.
    const unread = {};

    // A request's answer or failure. A closed tab or a superseded retry no longer runs
    // this attempt, so only a current attempt marks its tab.
    function settle(session, id, attempt, event) {
        const chat = state.sessions[session] && state.sessions[session][id];
        const current = chat != null && chat.status.kind === "running" && chat.status.attempt === attempt;
        dispatch(session, event);
        if (current && Layout.PanelState(id, session) !== "visible") {
            unread[`${session}\n${id}`] = true;
            refresh();
        }
    }

    function generate(session, id, attempt, turns) {
        const prompt = sidePrompt(turns);
        // No client deadline: the server ends a stalled request with the provider's timeouts and
        // answers it as a failure (`packages/gui-plugins/src/btw/model.ts`, `opencode#67674`).
        task.spawn(async () => {
            const res = await Server.RequestAsync("POST", `/api/session/${session}/generate`, {
                prompt,
            });
            if (!res.ok) {
                const message = res.error ? res.error.trim() : null;
                settle(session, id, attempt, {
                    type: "failed",
                    session,
                    id,
                    attempt,
                    failure: { reason: "error", message: message === "" ? null : message },
                });
                return;
            }
            const json = res.json || {};
            const text =
                json.data && typeof json.data === "object" && typeof json.data.text === "string"
                    ? json.data.text
                    : json.text;
            settle(session, id, attempt, {
                type: "succeeded",
                session,
                id,
                attempt,
                text: typeof text === "string" ? text : "",
                now: System.Now(),
            });
        });
    }

    function dispatch(session, event) {
        const before = state.sessions[session] && state.sessions[session][event.id];
        const effects = machine.step(state, event);
        if (before !== (state.sessions[session] && state.sessions[session][event.id])) {
            refresh();
        }
        for (const effect of effects) {
            if (effect.type === "persist-chat") {
                const doc = effect.chat;
                update(session, (list) => {
                    let found = false;
                    for (let i = 0; i < list.length; i++) {
                        if (list[i].id === effect.id) {
                            list[i] = doc;
                            found = true;
                            break;
                        }
                    }
                    if (!found) {
                        list.push(doc);
                    }
                });
            } else if (effect.type === "open-tab") {
                registerTarget(session, effect.id);
                Layout.OpenPanel("main", { instance: effect.id });
            } else if (effect.type === "delete-chat") {
                unregisterTarget(session, effect.id);
                update(session, (list) => {
                    for (let i = list.length - 1; i >= 0; i--) {
                        if (list[i].id === effect.id) {
                            list.splice(i, 1);
                        }
                    }
                });
            } else if (effect.type === "generate") {
                generate(session, effect.id, effect.attempt, effect.turns);
            }
        }
    }

    // The routed session's agent and model, as the app has them.
    function routed() {
        const s = Sessions.Routed();
        if (s == null || s.id === "") {
            return [null, null, null];
        }
        const model =
            s.modelId && s.modelId !== ""
                ? { providerID: s.providerId || "", id: s.modelId, variant: s.variant }
                : null;
        return [s, s.agent, model];
    }

    // Ctrl+Return in the host quote editor: send that one quote as the side chat's next turn.
    function sendRequested(target) {
        const info = targets[target];
        if (info == null) {
            return;
        }
        const { session, id } = info;
        const live = state.sessions[session] && state.sessions[session][id];
        if (live != null && live.status.kind === "running") {
            return;
        }
        const items = PanelQuotes.TakeSend(target) || [];
        const quote = items[0];
        if (quote == null) {
            return;
        }
        const question = buildQuestion("", [quote]);
        if (question === "") {
            return;
        }
        const [agent, model] = sessionChoice(session);
        const now = System.Now();
        const savedChat = machine.find(saved(session), id);
        refresh();
        dispatch(session, {
            type: "followed-up",
            session,
            id,
            question,
            display: "",
            quotes: [{ text: quote.text, comment: quote.comment || "" }],
            now,
            saved: savedChat,
            agent,
            model,
        });
    }

    PanelQuotes.Changed.Connect((target) => saveQuotesForTarget(target));
    PanelQuotes.SendRequested.Connect((target) => sendRequested(target));

    const env = {
        I18n,
        Models: ctx.GetService("Models"),
        Theme: ctx.GetService("Theme"),
        System,
        state,
        saved,
        editor,
        copied: {},
        refresh,
        unread: (session, id) => unread[`${session}\n${id}`] === true,
        activate: (session, id) => activate(session, id),
        targetKey,
        registerTarget,
        setBusy,
        quotesList: (session, id) => PanelQuotes.List(targetKey(session, id)) || [],
        quoteRevision: (session, id) => PanelQuotes.Revision(targetKey(session, id)) || 0,
        persistQuotes: (session, id, list) => persistQuotes(session, id, list),
        forget: (session, id) => {
            const key = draftKey(session, id);
            delete drafts[key];
            savePersistedDraft(session, id, "");
            savePersistedQuotes(session, id, []);
            if (activeDraft === key) {
                activeDraft = null;
                activeInfo = null;
                editor.SetText("");
            }
            unregisterTarget(session, id);
        },
        followUp: (session, id, text) => {
            const typed = (text || "").trim();
            const key = draftKey(session, id);
            const live = state.sessions[session] && state.sessions[session][id];
            const savedChat = machine.find(saved(session), id);
            if ((live == null && savedChat == null) || (live != null && live.status.kind === "running")) {
                return;
            }
            const quotes = PanelQuotes.Drain(targetKey(session, id)) || [];
            const question = buildQuestion(typed, quotes);
            if (question === "") {
                return;
            }
            persistQuotes(session, id, []);
            const [agent, model] = sessionChoice(session);
            const now = System.Now();
            editor.SetText("");
            if (activeDraft === key) {
                drafts[key] = "";
            }
            savePersistedDraft(session, id, "");
            refresh();
            dispatch(session, {
                type: "followed-up",
                session,
                id,
                question,
                display: typed,
                quotes,
                now,
                saved: savedChat,
                agent,
                model,
            });
        },
        retry: (session, id) => {
            const [agent, model] = sessionChoice(session);
            dispatch(session, {
                type: "retried",
                session,
                id,
                now: System.Now(),
                saved: machine.find(saved(session), id),
                agent,
                model,
            });
        },
    };

    ctx.AddCommand({
        id: "ask",
        title: I18n.T("command.title"),
        description: I18n.T("command.description"),
        group: I18n.T("category.session"),
        section: "session",
        slash: { name: "btw", arguments: true },
        hidden: true,
        // Offered only while a session is open in a desktop-width window.
        requiresSession: true,
        enabled: () => !Layout.Narrow(),
        run: (input) => {
            const question = (input || "").trim();
            if (question === "") {
                Toast.Info(I18n.T("question.required"));
                return null;
            }
            const [session, agent, model] = routed();
            if (session == null) {
                return null;
            }
            const now = System.Now();
            counter += 1;
            const id = `${now.toString(16)}${counter.toString(16).padStart(4, "0")}`;
            registerTarget(session.id, id);
            dispatch(session.id, {
                type: "asked",
                session: session.id,
                id,
                info: { question, created: now, agent, model },
            });
            return null;
        },
    });

    // One tab per question, titled by it.
    ctx.AddPanel({
        id: "main",
        title: I18n.T("tab.title"),
        icon: "comment",
        transient: true,
        list: (session, open) => {
            const stored = saved(session);
            const tabs = [];
            for (const id of open) {
                const question = machine.tab(state, stored, session, id);
                if (question) {
                    tabs.push({ instance: id, title: question });
                }
            }
            return tabs;
        },
        render: (view, props) => {
            // Shown on screen, the tab's answer is read (`renderer.tsx`: `btw.seen` while the panel
            // is visible).
            const id = props.instance ?? "";
            const key = `${props.sessionId}\n${id}`;
            if (unread[key] && Layout.PanelState(id, props.sessionId) === "visible") {
                delete unread[key];
                task.defer(refresh);
            }
            registerTarget(props.sessionId, id);
            if (activeDraft == null) {
                env.activate(props.sessionId, id);
            }
            const [phase] = machine.view(state, saved(props.sessionId), props.sessionId, id);
            setBusy(props.sessionId, id, phase.kind === "running");
            return getPanel().render(env, view, props);
        },
        label: (view, props) => getPanel().label(env, view, props),
        onFocus: (props) => {
            registerTarget(props.sessionId, props.instance ?? "");
            env.activate(props.sessionId, props.instance ?? "");
        },
        onClose: (props) => {
            if (props.instance) {
                env.forget(props.sessionId, props.instance);
                for (const key of Object.keys(env.copied)) {
                    if (key.indexOf(`${props.instance}:`) === 0) {
                        delete env.copied[key];
                    }
                }
                delete unread[`${props.sessionId}\n${props.instance}`];
                dispatch(props.sessionId, {
                    type: "removed",
                    session: props.sessionId,
                    id: props.instance,
                });
            }
        },
    });
});
