// Desktop's built-in BTW plugin (`packages/gui-plugins/src/btw`): `/btw <question>` asks the
// session's model a side question (`POST /api/session/:id/generate`), without adding to the
// conversation, and shows it in a tab of its own. Each tab is a side chat: the question as a
// prompt, Working while it runs, the answer as a reply, and a composer for follow-up questions.
// Each tab's chat is kept in the session's store until the tab closes.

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
    const Popover = ctx.GetService("Popover");
    const chats = Store.SessionValue("chats", { chats: [] });
    const state = machine.new();
    // Window-half redraw signal: bumps only this plugin half's epoch without invalidating unrelated plugins.
    const changed = ctx.CreateSignal();
    function refresh() {
        changed.Fire();
    }
    // Ids handed out by this window, so two asks in one millisecond differ.
    let counter = 0;

    // One composer editor shared by every side-chat tab; each tab keeps its own draft while
    // another is focused. One comment editor edits the selected pending quote's comment.
    const editor = ctx.CreateEditor("");
    const commentEditor = ctx.CreateEditor("");
    const drafts = {};
    let activeDraft = null;

    function draftKey(session, id) {
        return `${session}\n${id}`;
    }

    function activate(session, id) {
        const key = draftKey(session, id);
        if (activeDraft != null && activeDraft !== key) {
            drafts[activeDraft] = editor.Text();
        }
        if (editingQuote != null && editingQuote.key !== key) {
            closeQuoteComment();
        }
        activeDraft = key;
        editor.SetText(drafts[key] ?? "");
    }

    editor.Changed.Connect((text) => {
        if (activeDraft != null) {
            drafts[activeDraft] = text;
        }
    });

    // Quotes selected inside a side-chat answer wait above its composer until sent, each with an
    // optional comment.
    const pendingQuotes = {};
    let quoteSeq = 0;
    let editingQuote = null;

    function quotesFor(session, id) {
        return pendingQuotes[draftKey(session, id)] || [];
    }

    function quoteCommentOpen() {
        return Popover.IsOpen("quote-comment");
    }

    function quoteEditing(session, id, quoteId) {
        return (
            editingQuote != null &&
            editingQuote.key === draftKey(session, id) &&
            editingQuote.quoteId === quoteId &&
            quoteCommentOpen()
        );
    }

    function editingQuoteFor(session, id) {
        return editingQuote != null && editingQuote.key === draftKey(session, id) && quoteCommentOpen()
            ? editingQuote.quoteId
            : null;
    }

    function closeQuoteComment() {
        if (editingQuote == null && !quoteCommentOpen()) {
            return;
        }
        editingQuote = null;
        commentEditor.Blur();
        Popover.Close();
        refresh();
    }

    function toggleQuoteComment(session, id, quoteId, anchorKey) {
        if (quoteEditing(session, id, quoteId)) {
            closeQuoteComment();
            return;
        }
        const quote = quotesFor(session, id).find((q) => q.id === quoteId);
        if (quote == null) {
            return;
        }
        editingQuote = { key: draftKey(session, id), quoteId };
        commentEditor.SetText(quote.comment || "");
        refresh();
        const anchor = anchorKey || `btw-quote-${quoteId}`;
        Popover.Open({
            id: "quote-comment",
            anchorKey: anchor,
            side: anchor === "plugin-quote-anchor" ? "bottom" : "top",
            align: anchor === "plugin-quote-anchor" ? "center" : "start",
            gap: 8,
            data: { session, id, quoteId },
        });
        commentEditor.Focus();
    }

    commentEditor.Changed.Connect((text) => {
        if (editingQuote == null) {
            return;
        }
        const list = pendingQuotes[editingQuote.key];
        if (!list) {
            return;
        }
        const quote = list.find((q) => q.id === editingQuote.quoteId);
        if (quote != null) {
            quote.comment = text;
        }
    });

    function quoteBlock(text) {
        return text
            .split("\n")
            .map((line) => (line === "" ? ">" : `> ${line}`))
            .join("\n");
    }

    function addQuote(session, id, text) {
        const quote = (text || "").trim();
        if (quote === "") {
            return;
        }
        const key = draftKey(session, id);
        quoteSeq += 1;
        const quoteId = quoteSeq;
        pendingQuotes[key] = (pendingQuotes[key] || []).concat([{ id: quoteId, text: quote, comment: "" }]);
        activate(session, id);
        refresh();
        toggleQuoteComment(session, id, quoteId, "plugin-quote-anchor");
    }

    function removeQuote(session, id, quoteId) {
        const key = draftKey(session, id);
        const list = pendingQuotes[key];
        if (!list) {
            return;
        }
        const next = list.filter((q) => q.id !== quoteId);
        if (next.length === 0) {
            delete pendingQuotes[key];
        } else {
            pendingQuotes[key] = next;
        }
        if (editingQuote != null && editingQuote.key === key && editingQuote.quoteId === quoteId) {
            editingQuote = null;
            commentEditor.SetText("");
            commentEditor.Blur();
            Popover.Close();
        }
        refresh();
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
                Layout.OpenPanel("main", { instance: effect.id });
            } else if (effect.type === "delete-chat") {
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

    const env = {
        I18n,
        Models: ctx.GetService("Models"),
        Theme: ctx.GetService("Theme"),
        System,
        state,
        saved,
        editor,
        commentEditor,
        copied: {},
        refresh,
        unread: (session, id) => unread[`${session}\n${id}`] === true,
        activate: (session, id) => activate(session, id),
        forget: (session, id) => {
            const key = draftKey(session, id);
            delete drafts[key];
            delete pendingQuotes[key];
            if (editingQuote != null && editingQuote.key === key) {
                editingQuote = null;
                commentEditor.SetText("");
                commentEditor.Blur();
                Popover.Close();
            }
            if (activeDraft === key) {
                activeDraft = null;
                editor.SetText("");
            }
        },
        quotesFor,
        addQuote,
        removeQuote,
        quoteEditing,
        editingQuoteFor,
        quoteCommentOpen,
        toggleQuoteComment,
        closeQuoteComment,
        followUp: (session, id, text) => {
            const typed = (text || "").trim();
            const key = draftKey(session, id);
            const quotes = pendingQuotes[key] || [];
            const live = state.sessions[session] && state.sessions[session][id];
            const savedChat = machine.find(saved(session), id);
            if ((live == null && savedChat == null) || (live != null && live.status.kind === "running")) {
                return;
            }
            const parts = [];
            if (typed !== "") {
                parts.push(typed);
            }
            for (const quote of quotes) {
                const block = quoteBlock(quote.text);
                const comment = (quote.comment || "").trim();
                parts.push(comment === "" ? block : `${block}\n\n${comment}`);
            }
            const question = parts.join("\n\n");
            if (question === "") {
                return;
            }
            const [agent, model] = sessionChoice(session);
            const now = System.Now();
            editor.SetText("");
            if (activeDraft != null) {
                drafts[activeDraft] = "";
            }
            if (editingQuote != null && editingQuote.key === key) {
                editingQuote = null;
                commentEditor.SetText("");
                commentEditor.Blur();
                Popover.Close();
            }
            delete pendingQuotes[key];
            refresh();
            dispatch(session, {
                type: "followed-up",
                session,
                id,
                question,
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

    ctx.AddPopover({
        id: "quote-comment",
        title: I18n.T("followUp.quoteCommentTitle"),
        width: 320,
        render: (view, props) => getPanel().quoteComment(env, view, props),
    });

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
            return getPanel().render(env, view, props);
        },
        label: (view, props) => getPanel().label(env, view, props),
        onFocus: (props) => env.activate(props.sessionId, props.instance ?? ""),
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
