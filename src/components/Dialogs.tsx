// Modal dialogs: which one is open, and what it holds, comes from the root's state.
// Spec: docs/spec/ui.md「モード」

import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { formatBuildTime } from "../model/buildTime";
import { isImeKey, modsOf } from "../model/input";
import { NO_MODS, type Mods } from "../model/navigation";
import { dialogView, type DialogVM } from "../presenters/chrome";
import { useView } from "../presenters/view";
import { dispatch } from "../root/dispatch";
import "../styles/chrome.css";

function Frame(props: { title: string; onOk?: () => void; focusOk?: boolean; wide?: boolean; children: ReactNode }) {
  return (
    // Nothing behind the dialog is pressed through it.
    <div className="dlg-overlay" onMouseDown={(e) => e.stopPropagation()}>
      <div className={props.wide ? "dlg wide" : "dlg"} role="dialog" aria-label={props.title}>
        <div className="dlg-title">{props.title}</div>
        <div className="dlg-body">{props.children}</div>
        <div className="dlg-buttons">
          {props.onOk && (
            <button type="button" className="dlg-btn default" onClick={props.onOk} autoFocus={props.focusOk}>
              OK
            </button>
          )}
          <button type="button" className="dlg-btn" onClick={() => dispatch({ type: "dialog.close" })}>
            {props.onOk ? "キャンセル" : "閉じる"}
          </button>
        </div>
      </div>
    </div>
  );
}

function TextDialog({ vm }: { vm: Extract<DialogVM, { kind: "text" }> }) {
  // The text being typed is the dialog's own until it is confirmed.
  const [text, setText] = useState(vm.initial);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const el = input.current;
    if (!el) return;
    el.focus();
    el.setSelectionRange(0, vm.selectLength ?? el.value.length);
  }, [vm.selectLength]);

  const confirm = (value: string, mods: Mods) => dispatch({ type: "dialog.confirm", text: value, mods });
  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    // Enter that confirms a Japanese conversion is not the end of the input.
    if (e.key === "Enter" && !isImeKey(e)) {
      e.preventDefault();
      confirm(text, modsOf(e));
    }
  };
  return (
    <Frame title={vm.title} onOk={() => confirm(text, NO_MODS)}>
      <label className="dlg-label">
        {vm.label}
        <input
          ref={input}
          className="dlg-input"
          value={text}
          spellCheck={false}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={onKeyDown}
        />
      </label>
      {vm.history.length > 0 && (
        <ul className="dlg-history">
          {vm.history.map((h) => (
            <li
              key={h}
              onClick={() => {
                setText(h);
                input.current?.focus();
              }}
              onDoubleClick={() => confirm(h, NO_MODS)}
            >
              {h}
            </li>
          ))}
        </ul>
      )}
    </Frame>
  );
}

function ExplorerDialog({ vm }: { vm: Extract<DialogVM, { kind: "explorer" }> }) {
  // Which rows are checked is the dialog's own until it is confirmed. All are, at first.
  const [checked, setChecked] = useState(() => vm.rows.map(() => true));
  const boxes = useRef<(HTMLInputElement | null)[]>([]);
  useEffect(() => boxes.current[0]?.focus(), []);

  const confirm = () => dispatch({ type: "dialog.import", chosen: checked.flatMap((c, i) => (c ? [i] : [])) });
  const onKeyDown = (e: KeyboardEvent<HTMLUListElement>) => {
    if (e.key === "Enter") {
      e.preventDefault();
      confirm();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const now = boxes.current.findIndex((b) => b === document.activeElement);
      const next = Math.min(vm.rows.length - 1, Math.max(0, now + (e.key === "ArrowDown" ? 1 : -1)));
      boxes.current[next]?.focus();
    }
  };
  return (
    // With no folder to choose, OK (which Enter presses) has the focus.
    <Frame title={vm.title} onOk={confirm} focusOk={vm.rows.length === 0} wide>
      <div className="dlg-label">{vm.label}</div>
      {vm.rows.length > 0 && (
        <ul className="dlg-checklist" onKeyDown={onKeyDown}>
          {vm.rows.map((r, i) => (
            <li key={i} className={r.windowStart ? "window-start" : undefined}>
              <label>
                <input
                  ref={(el) => {
                    boxes.current[i] = el;
                  }}
                  type="checkbox"
                  checked={checked[i]}
                  onChange={() => setChecked((c) => c.map((v, j) => (j === i ? !v : v)))}
                />
                <span className="dlg-check-text">
                  <div>{r.name}</div>
                  {r.path && <div className="dlg-check-sub">{r.path}</div>}
                </span>
              </label>
            </li>
          ))}
        </ul>
      )}
    </Frame>
  );
}

function AboutDialog({ vm }: { vm: Extract<DialogVM, { kind: "about" }> }) {
  return (
    <Frame title={vm.title}>
      <div className="dlg-about">
        <div className="dlg-about-name">Vesta</div>
        <div>バージョン {vm.version}</div>
        <div>ビルド {formatBuildTime(__BUILD_TIME__)}</div>
        <p>
          タブ型ファイラ Avesta を参考に、使いやすい形でリメイクしたものです。
          <br />
          https://github.com/khlizard/vesta
          <br />
          MIT ライセンス。アイコンは Lucide（ISC ライセンス）。
        </p>
      </div>
    </Frame>
  );
}

export function Dialogs() {
  const vm = useView(dialogView);
  if (!vm) return null;
  if (vm.kind === "about") return <AboutDialog vm={vm} />;
  if (vm.kind === "explorer") return <ExplorerDialog vm={vm} />;
  // `key`: a dialog opened anew starts from its own initial text.
  return <TextDialog key={vm.title} vm={vm} />;
}
