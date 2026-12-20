"""Render assets/demo.svg from a recorded Claude Code session.

The demo is not drawn by hand. It is a real Claude Code session that used the
Kremis MCP server, recorded once and kept in session.json; this script turns it
into the animated SVG at the top of the README.

    python assets/demo/render.py                 # session.json -> assets/demo.svg
                                                 #   and assets/demo-narrow.svg
    python assets/demo/render.py import RAW_DIR  # raw recording -> session.json

demo-narrow.svg is the same session laid out in 48 columns instead of 98. Shrunk
to a phone screen, the wide one draws its 13px text at about 5px; the narrow one
keeps it near 10px.

Recording (what produced session.json, on 2026-12-20): a release build of this
repository, an empty database, and one Claude Code session in which each prompt
of manifest.json was a turn:

    claude -p "<prompt>" --model sonnet --output-format stream-json --verbose \
        --setting-sources project --tools "" --strict-mcp-config \
        --mcp-config mcp.json --allowedTools mcp__kremis \
        --session-id <id>        # then --resume <id> for each later prompt

with mcp.json starting target/release/kremis-mcp for that database. The raw
stream-json of turn N is RAW_DIR/turnN.jsonl, and RAW_DIR/server-endpoint.json
is the <database>.endpoint file the server published while it served them.
`import` keeps only what the demo needs and nothing of the machine: the model,
the prompts, the tool calls with their results, the replies, and the version
the server reported.

Every line of the session in the SVG comes from session.json. manifest.json
only chooses which reply sentences to show; each one must occur verbatim in the
recorded reply, or rendering stops. Elided text is marked with an ellipsis.
"""

import json
import sys
import textwrap
from datetime import date
from pathlib import Path
from xml.sax.saxutils import escape

HERE = Path(__file__).resolve().parent
MANIFEST = HERE / "manifest.json"
SESSION = HERE / "session.json"
# (file, viewBox width, columns): 13px monospace is about 7.8px a character.
LAYOUTS = [
    (HERE.parent / "demo.svg", 860, 98),
    (HERE.parent / "demo-narrow.svg", 440, 48),
]

LINE = 19
TOP = 70
CYCLE = 32.0
FOOT_CHAR = 6.6  # the 11px footer, per character


def fit(text, columns, **options):
    """Wrap only what does not fit, so a line that fits is never rewritten."""
    return [text] if len(text) <= columns else textwrap.wrap(text, columns, **options)


def read_turn(path):
    """One turn of raw stream-json -> (model, events). Only fields named here survive."""
    model, events, results = None, [], {}
    for raw in path.read_text(encoding="utf-8").splitlines():
        message = json.loads(raw)
        kind = message.get("type")
        if kind == "system" and message.get("subtype") == "init":
            model = message["model"]
        elif kind == "assistant":
            for block in message["message"]["content"]:
                if block["type"] == "text":
                    events.append({"text": block["text"]})
                elif block["type"] == "tool_use":
                    events.append(
                        {
                            "id": block["id"],
                            "tool": block["name"].split("__")[-1],
                            "input": block["input"],
                        }
                    )
        elif kind == "user":
            content = message["message"]["content"]
            for block in content if isinstance(content, list) else []:
                if block.get("type") == "tool_result":
                    body = block["content"]
                    if not isinstance(body, str):
                        body = "".join(part.get("text", "") for part in body)
                    results[block["tool_use_id"]] = body
    for event in events:
        if "tool" in event:
            event["result"] = results[event.pop("id")]
    return model, events


def import_raw(raw_dir):
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    endpoint = json.loads((raw_dir / "server-endpoint.json").read_text(encoding="utf-8"))
    turns, models = [], set()
    for number, turn in enumerate(manifest["turns"], start=1):
        model, events = read_turn(raw_dir / f"turn{number}.jsonl")
        models.add(model)
        turns.append({"prompt": turn["prompt"], "events": events})
    if len(models) != 1:
        sys.exit(f"the turns ran on different models: {sorted(models)}")
    session = {
        "model": models.pop(),
        "kremis": endpoint["version"],
        "recorded": date.today().isoformat(),
        "turns": turns,
    }
    SESSION.write_text(
        json.dumps(session, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n"
    )
    print(f"wrote {SESSION.name}: {len(turns)} turns, {session['model']}, kremis {session['kremis']}")


def compact(tool, args):
    if tool == "kremis_ingest_sequence":
        signals = [f'{s["entity_id"]} {s["attribute"]}={s["value"]}' for s in args["signals"]]
        return f"{tool}  " + " · ".join(signals)
    if not args:
        return f"{tool}()"
    return f"{tool}  " + " ".join(f"{key}={value}" for key, value in args.items())


def result_class(line):
    if line.startswith("Proof of absence: "):
        return "result g-absence"
    if line.startswith("Grounding: "):
        return "result g-" + line.split(": ", 1)[1].strip()
    return "result"


def render(output, width, wrap):
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    session = json.loads(SESSION.read_text(encoding="utf-8"))
    if [t["prompt"] for t in manifest["turns"]] != [t["prompt"] for t in session["turns"]]:
        sys.exit("manifest.json and session.json disagree on the prompts")

    groups = []  # (delay in seconds, [(css class, text, indent)])
    for shown, turn in zip(manifest["turns"], session["turns"]):
        prompt = [("prompt", line, 0) for line in textwrap.wrap("> " + turn["prompt"], wrap)]
        groups.append((1.6, [("gap", "", 0)] + prompt))
        replies = [event["text"] for event in turn["events"] if "text" in event]
        for event in turn["events"]:
            if "tool" not in event or event["tool"] in shown.get("hide_tools", []):
                continue
            call = "● " + compact(event["tool"], event["input"])
            tool = fit(call, wrap - 2, subsequent_indent="  ")
            groups.append((1.1, [("tool", line, 2) for line in tool]))
            body = [
                (result_class(line), part, 4)
                for line in event["result"].splitlines()
                if line.strip()
                for part in textwrap.wrap(line, wrap - 4, break_long_words=True)
            ]
            groups.append((0.6, body))
        reply = replies[-1]
        for sentence in shown["sentences"]:
            if sentence not in reply:
                sys.exit(f"not in the recorded reply to {turn['prompt']!r}: {sentence!r}")
        text = " … ".join(shown["sentences"]) + " …"
        groups.append((1.2, [("reply", line, 2) for line in textwrap.wrap(text, wrap + 2)]))
    caption = [line for sentence in manifest["caption"] for line in fit(sentence, wrap)]
    groups.append((1.4, [("gap", "", 0)] + [("caption", line, 0) for line in caption]))

    elapsed, times = 0.0, []
    for delay, _ in groups:
        elapsed += delay
        times.append(elapsed)
    scale = (CYCLE - manifest["hold_seconds"]) / times[-1]

    keyframes, body, y = [], [], TOP
    for index, ((_, lines), at) in enumerate(zip(groups, times)):
        start = at * scale / CYCLE * 100
        keyframes.append(
            f"@keyframes g{index} {{ 0%, {start:.2f}% {{ opacity: 0 }} "
            f"{start + 0.6:.2f}%, 100% {{ opacity: 1 }} }}"
        )
        texts = []
        for css, text, indent in lines:
            if css == "gap":
                y += LINE // 2
                continue
            texts.append(
                f'<text x="{20 + indent * 8}" y="{y}" class="t {css}" '
                f'xml:space="preserve">{escape(text)}</text>'
            )
            y += LINE
        body.append(f'<g style="animation: g{index} {CYCLE:g}s infinite">' + "".join(texts) + "</g>")
    footer = fit(manifest["footer"].format(**session), int((width - 40) / FOOT_CHAR))
    height = y + 34 + 14 * (len(footer) - 1)
    foot = "\n".join(
        f'  <text x="20" y="{height - 14 * (len(footer) - row)}" class="t foot">{escape(line)}</text>'
        for row, line in enumerate(footer)
    )

    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" role="img" aria-label="{escape(manifest['alt'], {'"': '&quot;'})}">
  <!-- Generated by assets/demo/render.py from assets/demo/session.json: edit those, not this. -->
  <style>
{chr(10).join('    ' + rule for rule in keyframes)}
    .t {{ font-family: 'SF Mono', 'Cascadia Code', 'Fira Code', Consolas, monospace; font-size: 13px; }}
    .prompt {{ fill: #e2e8f0; font-weight: bold; }}
    .tool {{ fill: #7dd3fc; }}
    .result {{ fill: #94a3b8; }}
    .reply {{ fill: #e2e8f0; }}
    .caption {{ fill: #fbbf24; }}
    .g-fact, .g-absence {{ fill: #4ade80; font-weight: bold; }}
    .g-inference {{ fill: #7dd3fc; font-weight: bold; }}
    .g-unknown {{ fill: #fbbf24; font-weight: bold; }}
    .foot {{ fill: #64748b; font-size: 11px; }}
  </style>
  <rect width="{width}" height="{height}" rx="10" fill="#111111"/>
  <rect width="{width}" height="36" rx="10" fill="#2a2a2a"/>
  <rect y="26" width="{width}" height="10" fill="#2a2a2a"/>
  <circle cx="20" cy="18" r="6" fill="#f87171"/>
  <circle cx="40" cy="18" r="6" fill="#fbbf24"/>
  <circle cx="60" cy="18" r="6" fill="#4ade80"/>
  <text x="{width // 2}" y="22" text-anchor="middle" class="t result" font-size="12">{escape(manifest['title'])}</text>
{chr(10).join('  ' + group for group in body)}
{foot}
</svg>
"""
    output.write_text(svg, encoding="utf-8", newline="\n")
    print(f"wrote {output.relative_to(HERE.parent.parent)}: {len(groups)} groups, {width}x{height}")


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "import":
        import_raw(Path(sys.argv[2]))
    elif len(sys.argv) == 1:
        for layout in LAYOUTS:
            render(*layout)
    else:
        sys.exit(__doc__)
