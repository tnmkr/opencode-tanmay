// The side chats of every session (`machine.ts`): one chat per tab, each asked once and then
// followed up as a conversation, retried on demand. `step` takes an event and returns the effects
// to run against the server and the session store; chats this window never touched are read from
// the store.

const machine = {};

machine.new = function () {
    return { issued: 0, sessions: {} };
};

function live(state, session, id) {
    const chats = state.sessions[session];
    return chats ? (chats[id] ?? null) : null;
}

function put(state, session, id, chat) {
    const chats = state.sessions[session] || {};
    chats[id] = chat;
    state.sessions[session] = chats;
}

function trim(s) {
    return (s || "").trim();
}

function quoteList(list) {
    return Array.isArray(list)
        ? list.map((q) => ({ text: String((q && q.text) || ""), comment: String((q && q.comment) || "") }))
        : [];
}

function turn(t) {
    const out = {
        question: t.question || "",
        created: t.created,
        agent: t.agent,
        model: t.model,
    };
    if (typeof t.display === "string") {
        out.display = t.display;
    }
    if (Array.isArray(t.quotes)) {
        out.quotes = quoteList(t.quotes);
    }
    if (t.answer != null) {
        out.answer = t.answer;
    }
    if (t.duration != null) {
        out.duration = t.duration;
    }
    return out;
}

// A stored chat's turns, migrating a single-question chat saved before follow-ups existed.
function turnsOf(saved) {
    if (saved && Array.isArray(saved.turns) && saved.turns.length > 0) {
        return saved.turns.map(turn);
    }
    return [
        turn({
            question: saved.question,
            created: saved.created,
            agent: saved.agent,
            model: saved.model,
            answer: saved.answer,
            duration: saved.duration,
        }),
    ];
}

function infoOf(saved, turns) {
    const first = turns[0] || {};
    return {
        question: saved.question || first.question || "",
        created: saved.created != null ? saved.created : first.created,
        agent: saved.agent != null ? saved.agent : first.agent,
        model: saved.model != null ? saved.model : first.model,
    };
}

function docOf(id, chat) {
    return {
        id,
        question: chat.info.question,
        created: chat.info.created,
        agent: chat.info.agent,
        model: chat.info.model,
        turns: chat.turns.map(turn),
    };
}

function fromSaved(saved) {
    const turns = turnsOf(saved);
    return { info: infoOf(saved, turns), turns };
}

// The running chat of `attempt`, if it still is.
function running(state, session, id, attempt) {
    const c = live(state, session, id);
    if (c && c.status.kind === "running" && c.status.attempt === attempt) {
        return [c, c.status.started];
    }
    return [null, 0];
}

machine.step = function (state, event) {
    if (event.type === "asked") {
        const question = trim(event.info.question);
        if (question === "" || live(state, event.session, event.id)) {
            return [];
        }
        state.issued += 1;
        const attempt = state.issued;
        const info = { ...event.info, question };
        const first = {
            question,
            display: typeof info.display === "string" ? info.display : question,
            quotes: quoteList(info.quotes),
            created: info.created,
            agent: info.agent,
            model: info.model,
        };
        const chat = {
            info,
            turns: [first],
            status: { kind: "running", attempt, started: info.created ?? 0 },
        };
        put(state, event.session, event.id, chat);
        return [
            { type: "persist-chat", id: event.id, chat: docOf(event.id, chat) },
            { type: "open-tab", id: event.id },
            { type: "generate", id: event.id, attempt, turns: chat.turns.map(turn) },
        ];
    } else if (event.type === "followed-up") {
        const question = trim(event.question);
        if (question === "") {
            return [];
        }
        const current = live(state, event.session, event.id);
        if (current && current.status.kind === "running") {
            return [];
        }
        const base = current ? { info: current.info, turns: current.turns.map(turn) } : event.saved ? fromSaved(event.saved) : null;
        if (base == null) {
            return [];
        }
        state.issued += 1;
        const attempt = state.issued;
        const created = event.now ?? 0;
        const previous = base.turns[base.turns.length - 1];
        const next = {
            question,
            display: typeof event.display === "string" ? event.display : question,
            quotes: quoteList(event.quotes),
            created,
            agent: event.agent != null && event.agent !== "" ? event.agent : previous && previous.agent,
            model: event.model != null ? event.model : previous && previous.model,
        };
        const turns = base.turns.concat([next]);
        const chat = {
            info: base.info,
            turns,
            status: { kind: "running", attempt, started: created },
        };
        put(state, event.session, event.id, chat);
        return [
            { type: "persist-chat", id: event.id, chat: docOf(event.id, chat) },
            { type: "generate", id: event.id, attempt, turns: turns.map(turn) },
        ];
    } else if (event.type === "retried") {
        // A stored chat this window never asked (one restored after a reload) is retryable too.
        const c = live(state, event.session, event.id);
        let info;
        let turns;
        if (c) {
            if (c.status.kind !== "failed") {
                return [];
            }
            info = { ...c.info };
            turns = c.turns.map(turn);
        } else if (event.saved) {
            const savedTurns = turnsOf(event.saved);
            const last = savedTurns[savedTurns.length - 1];
            if (last == null || trim(last.answer || "") !== "") {
                return [];
            }
            info = infoOf(event.saved, savedTurns);
            turns = savedTurns;
        } else {
            return [];
        }
        state.issued += 1;
        const attempt = state.issued;
        const last = turns[turns.length - 1];
        if (last == null) {
            return [];
        }
        if (event.agent && event.agent !== "") {
            info.agent = event.agent;
            last.agent = event.agent;
        }
        if (event.model) {
            info.model = event.model;
            last.model = event.model;
        }
        delete last.answer;
        delete last.duration;
        const chat = {
            info,
            turns,
            status: { kind: "running", attempt, started: event.now ?? 0 },
        };
        put(state, event.session, event.id, chat);
        return [{ type: "generate", id: event.id, attempt, turns: turns.map(turn) }];
    } else if (event.type === "succeeded") {
        const [chat, started] = running(state, event.session, event.id, event.attempt);
        if (chat == null) {
            return [];
        }
        const answer = trim(event.text);
        // A reply without visible text is a failure the user can retry, not an empty answer.
        if (answer === "") {
            put(state, event.session, event.id, {
                info: chat.info,
                turns: chat.turns,
                status: { kind: "failed", failure: { reason: "empty" } },
            });
            return [];
        }
        const duration = Math.max((event.now ?? 0) - started, 0);
        const turns = chat.turns.map(turn);
        const last = turns[turns.length - 1];
        if (last == null) {
            return [];
        }
        last.answer = answer;
        last.duration = duration;
        const next = { info: chat.info, turns, status: { kind: "answered" } };
        put(state, event.session, event.id, next);
        return [{ type: "persist-chat", id: event.id, chat: docOf(event.id, next) }];
    } else if (event.type === "failed") {
        const [chat] = running(state, event.session, event.id, event.attempt);
        if (chat) {
            put(state, event.session, event.id, {
                info: chat.info,
                turns: chat.turns,
                status: { kind: "failed", failure: event.failure },
            });
        }
        return [];
    }
    // A request still running answers into no chat (its attempt is gone), so it needs no abort.
    const chats = state.sessions[event.session];
    if (chats) {
        delete chats[event.id];
        if (Object.keys(chats).length === 0) {
            delete state.sessions[event.session];
        }
    }
    return [{ type: "delete-chat", id: event.id }];
};

function find(saved, id) {
    for (const s of saved) {
        if (s.id === id) {
            return s;
        }
    }
    return null;
}

machine.find = find;

// The question `id`'s tab shows: the live chat's first question, else the stored one's; null when
// it has none.
machine.tab = function (state, saved, session, id) {
    const c = live(state, session, id);
    if (c) {
        return c.info.question;
    }
    const s = find(saved, id);
    if (s == null) {
        return null;
    }
    const turns = turnsOf(s);
    return s.question || (turns[0] && turns[0].question) || null;
};

// What `id`'s panel shows: its phase, the chat's first question info, and every turn in order.
machine.view = function (state, saved, session, id) {
    const c = live(state, session, id);
    if (c) {
        const turns = c.turns.map(turn);
        const st = c.status;
        if (st.kind === "running") {
            return [{ kind: "running" }, c.info, turns];
        }
        if (st.kind === "failed") {
            return [{ kind: "failed", failure: st.failure }, c.info, turns];
        }
        return [{ kind: "answered" }, c.info, turns];
    }
    const s = find(saved, id);
    if (s == null) {
        return [{ kind: "missing" }, null, []];
    }
    const turns = turnsOf(s);
    const info = infoOf(s, turns);
    const last = turns[turns.length - 1];
    if (last == null || last.answer == null) {
        return [{ kind: "failed", failure: { reason: "interrupted" } }, info, turns];
    }
    const answer = trim(last.answer);
    // Builds before this machine stored a blank reply as the answer.
    if (answer === "") {
        return [{ kind: "failed", failure: { reason: "empty" } }, info, turns];
    }
    return [{ kind: "answered" }, info, turns];
};

module.exports = machine;
