// A side chat's tab (`panel.tsx`): every question as a prompt with its agent, model and time,
// each answer as a reply with Copy and its agent, model and duration, Working while the latest
// question runs, or why it failed with Retry. A composer under the conversation asks follow-up
// questions. Its label in the strip is the first question beside the comment icon.

const ui = require("@opencode/ui");
const machine = require("./machine");

const panel = {};

// `md:max-w-session`: the timeline's width.
const SESSION_W = 744;
// A prompt bubble's widest (`min(82%, 64ch)` at 14 pt Inter, as the timeline's).
const BUBBLE_MAX = 565;

function capitalize(s) {
    if (s == null || s === "") {
        return "";
    }
    return s.slice(0, 1).toUpperCase() + s.slice(1);
}

// The model's name in the catalog (else its id), with a variant other than default after it.
function modelLabel(env, m) {
    if (m == null) {
        return "";
    }
    const name = env.Models.Get(m.providerID, m.id).modelName || m.id;
    if (m.variant == null || m.variant === "" || m.variant === "default") {
        return name;
    }
    return env.I18n.T("modelVariant", { model: name, variant: capitalize(m.variant) });
}

const LABEL_ICON = Object.freeze({ size: 16, color: "text-muted" });
const LABEL_TEXT = Object.freeze({
    size: 13,
    weight: "regular",
    lineHeight: 20,
    color: "text-muted",
    truncate: true,
    shrink: true,
    minW: 0,
});

panel.label = function (env, view, props) {
    const id = props.instance ?? "";
    const title =
        machine.tab(env.state, env.saved(props.sessionId), props.sessionId, id) ??
        env.I18n.T("tab.title");
    // A label of its own keeps the trigger's ink, selected or not (`flex items-center gap-1.5`).
    const unread = env.unread(props.sessionId, id);
    return view.Memo(`btw-label-${id}`, unread ? `${title}\n` : title, () => {
        const children = [
            ui.icon("comment", LABEL_ICON),
            ui.text(title, LABEL_TEXT),
        ];
        if (unread) {
            // `size-1.5 shrink-0 rounded-full bg-v2-state-fg-info`, named for a reader.
            children.push(
                ui.box({
                    role: "img",
                    label: env.I18n.T("tab.unread"),
                    w: 6,
                    h: 6,
                    radius: 3,
                    fill: "status-info",
                })
            );
        }
        return ui.row({ shrink: true, minW: 0, gap: 6, align: "center" }, children);
    });
};

// Desktop's `IconButton size="normal" variant="ghost-muted"` with the copy glyph (a check once
// copied) at 14, its tooltip above.
const COPY = Object.freeze({
    role: "button",
    helpSide: "top",
    w: 24,
    h: 24,
    center: true,
    radius: 6,
    hover: "surface-hover",
    press: "surface-press",
    hoverTransition: "instant",
});
const COPY_ICON = Object.freeze({ size: 14, color: "icon-weak" });

// `COPY_FEEDBACK_MS`: how long the check and "Copied" stay after a press.
const COPIED_S = 2;
// Each mark's press, so a press again restarts its time.
const presses = {};

// Marks chat turn `key`'s `field` Copy as having copied `text` for `COPIED_S` (`createCopyFeedback`).
function markCopied(env, key, field, text) {
    const m = env.copied[key] || {};
    if (field === "question") {
        m.question = text;
    } else {
        m.answer = text;
    }
    env.copied[key] = m;
    const slot = `${key}/${field}`;
    const press = (presses[slot] ?? 0) + 1;
    presses[slot] = press;
    env.refresh();
    task.delay(COPIED_S, () => {
        const now = env.copied[key];
        if (presses[slot] !== press || now == null) {
            return;
        }
        if (field === "question") {
            now.question = null;
        } else {
            now.answer = null;
        }
        env.refresh();
    });
}

function copyButton(key, copied, tip, onPress) {
    // `forceOpen`: "Copied" stays up while the check shows, though the press hid the tooltip.
    return ui.row(COPY, { key, label: tip, help: tip, helpOpen: copied, onPress }, [
        ui.icon(copied ? "check" : "outline-copy", COPY_ICON),
    ]);
}

// Props every use shares, frozen: the host decodes a frozen object once and copies the node.
const META = Object.freeze({
    size: 12,
    weight: "regular",
    lineHeight: 18,
    tracking: 0.05,
    color: "text-faint",
    noWrap: true,
});
const META_CUT = Object.freeze({
    size: 12,
    weight: "regular",
    lineHeight: 18,
    tracking: 0.05,
    color: "text-faint",
    noWrap: true,
    truncate: true,
    shrink: true,
    minW: 0,
});
const QUESTION = Object.freeze({
    size: 14,
    weight: "regular",
    lineHeight: 21,
    color: "text-chrome",
    wrap: true,
    selectable: true,
    // `user-message-text` is `dir="auto"`: a question in Arabic reads from the right.
    dir: "auto",
});

const PROMPT_ROW = Object.freeze({ w: "full", justify: "end" });
// Matches the timeline's user bubble container (`min(82%, 64ch)`, `message-part.css`).
const BUBBLE_SLOT = Object.freeze({ w: "82%", justify: "end" });
const PROMPT = Object.freeze({ w: "full", align: "end", hoverGroup: true });
const BUBBLE = Object.freeze({
    key: "btw-question",
    maxW: BUBBLE_MAX,
    shrink: true,
    px: 12,
    py: 8,
    radius: 10,
    fill: "surface-2",
});
const PROMPT_FOOTER = Object.freeze({
    key: "btw-question-footer",
    w: "full",
    h: 20,
    mt: 8,
    gap: 8,
    align: "center",
    revealOnHover: true,
});
const PROMPT_META = Object.freeze({ key: "btw-question-meta", minW: 0, shrink: true, align: "center" });
const ANSWER = Object.freeze({ key: "btw-answer", w: "full", mt: 24, hoverGroup: true });
const ANSWER_COPY = Object.freeze({ ml: -2 });
const ANSWER_FOOTER = Object.freeze({
    key: "btw-answer-footer",
    h: 20,
    mt: 8,
    gap: 4,
    align: "center",
    revealOnHover: true,
});
const PANEL = Object.freeze({ key: "session-btw-panel", w: "full", h: "full", fill: "bg-base" });
const SCROLL = Object.freeze({
    key: "btw-scroll",
    w: "full",
    grow: 1,
    minH: 0,
    scrollY: true,
    align: "center",
});
const CONTENT = Object.freeze({ key: "btw-content", w: "full", maxW: SESSION_W, px: 24, pt: 24, pb: 32 });
const WORKING = Object.freeze({ key: "btw-working", role: "status", h: 36, pt: 12, align: "center" });
const WORKING_TEXT = Object.freeze({ size: 13, weight: "medium", lineHeight: 16 });
const COMPOSER_WRAP = Object.freeze({
    key: "btw-composer-wrap",
    w: "full",
    maxW: SESSION_W,
    px: 24,
    pt: 8,
    pb: 16,
});
const COMPOSER = Object.freeze({
    key: "btw-composer",
    w: "full",
    gap: 8,
    pad: 8,
    radius: 10,
    fill: "surface-2",
    border: "border-base",
    borderWidth: 0.5,
});
const COMPOSER_ROW = Object.freeze({ key: "btw-follow-up-row", w: "full", gap: 8, align: "end" });
const QUOTE_CARD = Object.freeze({
    w: "full",
    gap: 6,
    align: "center",
    pad: 6,
    radius: 6,
    fill: "surface-1",
    border: "border-base",
    borderWidth: 0.5,
});
const QUOTE_TEXT = Object.freeze({
    size: 12,
    weight: "regular",
    lineHeight: 18,
    color: "text-weak",
    wrap: true,
    grow: 1,
    minW: 0,
});
const QUOTE_COMMENT = Object.freeze({
    size: 12,
    weight: "regular",
    lineHeight: 18,
    color: "text-muted",
    wrap: true,
});

function meta(words, truncate) {
    return ui.text(words, truncate ? META_CUT : META);
}

// The question (`user-message`): its bubble at the end, and under it, while hovered, its agent,
// model and time with Copy message.
function prompt(env, view, key, question, agent, model, stamp) {
    const I18n = env.I18n;
    const marks = env.copied[key];
    const copied = marks != null && marks.question === question;
    const parts = [];
    for (const s of [agent, model]) {
        if (s !== "") {
            parts.push(s);
        }
    }
    const userMeta = parts.join("\u00a0\u00b7\u00a0");
    const line = [];
    if (userMeta !== "") {
        line.push(meta(userMeta, true));
    }
    if (userMeta !== "" && stamp !== "") {
        line.push(meta("\u00a0\u00b7\u00a0"));
    }
    if (stamp !== "") {
        line.push(meta(stamp));
    }
    const tip = I18n.T(copied ? "copied" : "copyMessage");
    // Column container lets wrapped text constrain along the cross axis (matching
    // `session-view`'s `user_bubble`), whereas a `row` keeps non-shrinking text on one line.
    return ui.col(PROMPT, { key: `btw-prompt-${key}` }, [
        ui.row(PROMPT_ROW, [
            ui.row(BUBBLE_SLOT, [
                ui.col(BUBBLE, [ui.text(question, QUESTION)]),
            ]),
        ]),
        ui.row(PROMPT_FOOTER, [
            ui.spacer(),
            ui.row(PROMPT_META, line),
            copyButton(
                `btw-copy-question-${key}`,
                copied,
                tip,
                () => {
                    env.System.CopyText(question);
                    markCopied(env, key, "question", question);
                }
            ),
        ]),
    ]);
}

// The answer (`text-part`): Markdown at 14, and under it, while hovered, Copy answer with its
// agent, model and duration.
function answered(env, view, key, answer, agent, model, duration, onQuote) {
    const I18n = env.I18n;
    const marks = env.copied[key];
    const copied = marks != null && marks.answer === answer;
    let dur = "";
    if (duration != null && duration >= 0) {
        const total = Math.round(duration / 1000);
        dur =
            total < 60
                ? I18n.T("duration.seconds", { count: I18n.Number(total) })
                : I18n.T("duration.minutesSeconds", {
                      minutes: I18n.Number(Math.floor(total / 60)),
                      seconds: I18n.Number(total % 60),
                  });
    }
    const parts = [];
    for (const s of [agent, model, dur]) {
        if (s !== "") {
            parts.push(s);
        }
    }
    const footer = [
        ui.box(ANSWER_COPY, [
            copyButton(
                `btw-copy-answer-${key}`,
                copied,
                I18n.T(copied ? "copied" : "copy"),
                () => {
                    env.System.CopyText(answer);
                    markCopied(env, key, "answer", answer);
                }
            ),
        ]),
    ];
    if (parts.length > 0) {
        footer.push(meta(parts.join(" \u00b7 "), true));
    }
    return ui.col({ ...ANSWER, key: `btw-answer-${key}` }, [
        ui.markdown({ key: `btw-answer-md-${key}`, source: answer, lineHeight: 25.2, w: "full", onQuote }),
        ui.row(ANSWER_FOOTER, footer),
    ]);
}

// Why it failed, and Retry (`flex flex-col items-start gap-3 pt-4`).
function failed(env, view, session, id, failure, key) {
    const I18n = env.I18n;
    let detail = null;
    if (failure.reason === "empty") {
        detail = I18n.T("error.empty");
    } else if (failure.reason === "error") {
        detail = failure.message;
    }
    const words = [
        ui.text(I18n.T("error"), { size: 13, weight: "regular", lineHeight: 19.5, color: "text-weak" }),
    ];
    if (detail) {
        words.push(
            ui.text(detail, { size: 12, weight: "regular", lineHeight: 18, color: "text-weak", wrap: true })
        );
    }
    return ui.col({ key: `btw-failed-${key}`, w: "full", gap: 12, pt: 16 }, [
        ui.col({ gap: 4 }, words),
        ui.row({}, [
            ui.button({
                key: `btw-retry-${key}`,
                text: I18n.T("retry"),
                variant: "outline",
                size: "small",
                onPress: () => {
                    env.retry(session, id);
                },
            }),
        ]),
    ]);
}

function quoteCard(env, session, id, quote) {
    const I18n = env.I18n;
    const editing = env.quoteEditing(session, id, quote.id);
    const comment = (quote.comment || "").trim();
    const commentTip = I18n.T(comment === "" ? "followUp.addQuoteComment" : "followUp.editQuoteComment");
    const removeTip = I18n.T("followUp.removeQuote");
    const preview = quote.text.length > 240 ? `${quote.text.slice(0, 240).trimEnd()}…` : quote.text;
    const body = [
        ui.text(
            preview
                .split("\n")
                .map((line) => (line === "" ? ">" : `> ${line}`))
                .join("\n"),
            QUOTE_TEXT
        ),
    ];
    if (comment !== "" && !editing) {
        body.push(ui.text(comment, QUOTE_COMMENT));
    }
    const rows = [
        ui.row({ key: `btw-quote-head-${quote.id}`, w: "full", gap: 6, align: "center" }, [
            ui.col(
                {
                    key: `btw-quote-body-${quote.id}`,
                    role: "button",
                    label: commentTip,
                    help: commentTip,
                    grow: 1,
                    minW: 0,
                    gap: 4,
                    onPress: () => env.toggleQuoteComment(session, id, quote.id),
                },
                body
            ),
            ui.iconButton({
                key: `btw-quote-comment-${quote.id}`,
                icon: "comment",
                label: commentTip,
                help: commentTip,
                size: "small",
                variant: "ghost-muted",
                onPress: () => env.toggleQuoteComment(session, id, quote.id),
            }),
            ui.iconButton({
                key: `btw-quote-remove-${quote.id}`,
                icon: "close",
                label: removeTip,
                help: removeTip,
                size: "small",
                variant: "ghost-muted",
                onPress: () => env.removeQuote(session, id, quote.id),
            }),
        ]),
    ];
    return ui.col({ ...QUOTE_CARD, key: `btw-quote-${quote.id}` }, rows);
}

// The floating comment popover for one pending sidechat quote.
panel.quoteComment = function (env, view, props) {
    const data = props && props.data && typeof props.data === "object" ? props.data : {};
    const session = String(data.session ?? "");
    const id = String(data.id ?? "");
    const quoteId = data.quoteId;
    const quote = env.quotesFor(session, id).find((q) => q.id === quoteId);
    if (quote == null) {
        return null;
    }
    const I18n = env.I18n;
    env.commentEditor.Version();
    const preview = quote.text.length > 280 ? `${quote.text.slice(0, 280).trimEnd()}…` : quote.text;
    return ui.col({ key: "btw-quote-comment-popover", w: "full", gap: 8, pad: 4 }, [
        ui.text(
            preview
                .split("\n")
                .map((line) => (line === "" ? ">" : `> ${line}`))
                .join("\n"),
            QUOTE_TEXT
        ),
        ui.field({
            key: "btw-quote-comment-popover-field",
            editor: env.commentEditor,
            multiline: true,
            grow: 1,
            shrink: true,
            minW: 0,
            minH: 36,
            maxH: 140,
            placeholder: I18n.T("followUp.quoteCommentPlaceholder"),
            label: I18n.T("followUp.quoteCommentPlaceholder"),
            onSubmit: () => env.closeQuoteComment(),
        }),
        ui.row({ key: "btw-quote-comment-popover-actions", w: "full", gap: 8, justify: "end", align: "center" }, [
            ui.button({
                key: "btw-quote-comment-done",
                text: I18n.T("followUp.quoteCommentDone"),
                variant: "outline",
                size: "small",
                onPress: () => env.closeQuoteComment(),
            }),
        ]),
    ]);
};

// The follow-up composer under the conversation. `Mod+Enter` or Send submits; the field is
// disabled while the latest turn is running.
function composer(env, view, session, id, running) {
    const I18n = env.I18n;
    const look = `${env.Theme.Current().id}:${env.Theme.IsDark()}:${I18n.Locale().id}`;
    const quotes = env.quotesFor(session, id);
    const editingQuote = env.editingQuoteFor(session, id);
    const empty = env.editor.Text().trim() === "" && quotes.length === 0;
    const quoteVersion = quotes.map((quote) => `${quote.id}:${quote.text}:${quote.comment || ""}`).join("\u0000");
    const commentOpen = env.quoteCommentOpen();
    return view.Memo(
        `btw-composer-${id}`,
        `${running}:${empty}:${quoteVersion}:${editingQuote ?? ""}:${commentOpen}:${env.editor.Version()}:${env.commentEditor.Version()}:${look}`,
        () => {
            const rows = quotes.map((quote) => quoteCard(env, session, id, quote));
            rows.push(
                ui.row(COMPOSER_ROW, [
                    ui.field({
                        key: "btw-follow-up",
                        editor: env.editor,
                        multiline: true,
                        grow: 1,
                        shrink: true,
                        minW: 0,
                        minH: 36,
                        maxH: 160,
                        placeholder: I18n.T("followUp.placeholder"),
                        label: I18n.T("followUp.placeholder"),
                        disabled: running,
                        onSubmit: (event) => env.followUp(session, id, event.text),
                    }),
                    ui.button({
                        key: "btw-follow-up-send",
                        text: I18n.T("followUp.send"),
                        variant: "outline",
                        size: "small",
                        disabled: running || empty,
                        onPress: () => env.followUp(session, id, env.editor.Text()),
                    }),
                ])
            );
            return ui.col({ w: "full", align: "center" }, [
                ui.col(COMPOSER_WRAP, [ui.col(COMPOSER, rows)]),
            ]);
        }
    );
}

panel.render = function (env, view, props) {
    const session = props.sessionId;
    const id = props.instance ?? "";
    const [phase, info, turns] = machine.view(env.state, env.saved(session), session, id);
    const body = [];
    const look = `${env.Theme.Current().id}:${env.Theme.IsDark()}:${env.I18n.Locale().id}`;
    if (info && phase.kind !== "missing" && turns.length > 0) {
        for (let index = 0; index < turns.length; index++) {
            const turn = turns[index];
            const last = index === turns.length - 1;
            const key = `${id}:${index}`;
            const agent = capitalize(turn.agent ?? info.agent ?? "");
            const model = modelLabel(env, turn.model ?? info.model);
            const stamp = turn.created != null ? env.I18n.Date(turn.created, "time") : "";
            const marks = env.copied[key];
            // The question and the answer are each built again only when what they show changes:
            // copying one keeps the other.
            const asked = marks != null && marks.question === turn.question;
            body.push(
                view.Memo(
                    `btw-prompt-${key}`,
                    `${turn.question}:${agent}:${model}:${stamp}:${asked}:${look}`,
                    () => prompt(env, view, key, turn.question, agent, model, stamp)
                )
            );
            if (turn.answer != null && !(last && (phase.kind === "running" || phase.kind === "failed"))) {
                const answer = turn.answer;
                const duration = turn.duration;
                const took = marks != null && marks.answer === answer;
                const onQuote = (event) => env.addQuote(session, id, event.text);
                body.push(
                    view.Memo(
                        `btw-answer-${key}`,
                        `${answer}:${agent}:${model}:${duration}:${took}:${look}`,
                        () => answered(env, view, key, answer, agent, model, duration, onQuote)
                    )
                );
            }
            if (last && phase.kind === "running") {
                body.push(ui.row(WORKING, [ui.shimmer(env.I18n.T("working"), WORKING_TEXT)]));
            } else if (last && phase.kind === "failed") {
                body.push(failed(env, view, session, id, phase.failure, key));
            }
        }
    }
    const children = [ui.col(SCROLL, [ui.col(CONTENT, body)])];
    if (info && phase.kind !== "missing") {
        children.push(composer(env, view, session, id, phase.kind === "running"));
    }
    return ui.col(PANEL, children);
};

module.exports = panel;
