import type { ConflictPolicy, DeletePolicy, ExcludeRule, ProfileInput, SyncMode, VerifyPolicy } from "../types";
import { t } from "../i18n/i18n";
import { api, errorMessage } from "../api/ipc";

// Hộp thoại chọn thư mục dùng plugin dialog của Tauri (không cho frontend truy cập FS).
async function pickFolder(): Promise<string | null> {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const selected = await open({ directory: true, multiple: false });
  return typeof selected === "string" ? selected : null;
}

const SYNC_MODES: SyncMode[] = ["update_a_to_b", "mirror_a_to_b", "two_way", "copy_missing_only", "verify_only"];
const CONFLICTS: ConflictPolicy[] = ["ask_every_time", "prefer_a", "prefer_b", "keep_both", "newer_wins"];
const DELETES: DeletePolicy[] = ["keep", "mirror", "ask"];
const VERIFIES: VerifyPolicy[] = ["none", "size", "hash"];

const SYNC_LABEL: Record<SyncMode, string> = {
  update_a_to_b: t("mode_update"),
  mirror_a_to_b: t("mode_mirror"),
  two_way: t("mode_twoway"),
  copy_missing_only: t("mode_copy_missing"),
  verify_only: t("mode_verify"),
};
const CONFLICT_LABEL: Record<ConflictPolicy, string> = {
  ask_every_time: t("conflict_ask"),
  prefer_a: t("conflict_prefer_a"),
  prefer_b: t("conflict_prefer_b"),
  keep_both: t("conflict_keep_both"),
  newer_wins: t("conflict_newer"),
};
const DELETE_LABEL: Record<DeletePolicy, string> = {
  keep: t("delete_keep"),
  mirror: t("delete_mirror"),
  ask: t("delete_ask"),
};
const VERIFY_LABEL: Record<VerifyPolicy, string> = {
  none: t("verify_none"),
  size: t("verify_size"),
  hash: t("verify_hash"),
};

const DEFAULT_RULES = ["*.tmp", "*.log", "node_modules/", "target/", ".git/", "**/.DS_Store", "Thumbs.db", "desktop.ini"];

export function renderWizard(onClose: () => void): HTMLElement {
  const overlay = document.createElement("div");
  overlay.className = "overlay";

  const modal = document.createElement("div");
  modal.className = "modal";
  modal.setAttribute("role", "dialog");
  modal.setAttribute("aria-label", t("new_profile"));

  const title = document.createElement("h2");
  title.textContent = t("new_profile");
  modal.appendChild(title);

  const nameInput = document.createElement("input");
  nameInput.type = "text";
  nameInput.placeholder = t("name");
  nameInput.className = "field";
  modal.appendChild(labeled(t("name"), nameInput));

  const folderA = document.createElement("input");
  folderA.type = "text";
  folderA.readOnly = true;
  folderA.className = "field";
  const btnA = folderButton(async () => {
    const p = await pickFolder();
    if (p) { folderA.value = p; void validate(); }
  });
  modal.appendChild(labeled(t("folder_a"), group(folderA, btnA)));

  const folderB = document.createElement("input");
  folderB.type = "text";
  folderB.readOnly = true;
  folderB.className = "field";
  const btnB = folderButton(async () => {
    const p = await pickFolder();
    if (p) { folderB.value = p; void validate(); }
  });
  modal.appendChild(labeled(t("folder_b"), group(folderB, btnB)));

  const status = document.createElement("div");
  status.className = "validation";
  modal.appendChild(status);

  const syncSel = select(SYNC_MODES.map((m) => ({ value: m, label: SYNC_LABEL[m] })));
  modal.appendChild(labeled(t("sync_mode"), syncSel));
  const modeWarn = document.createElement("div");
  modeWarn.className = "mode-warning";
  modeWarn.hidden = true;
  modeWarn.textContent = t("mode_experimental_warn");
  modal.appendChild(modeWarn);
  const updateModeWarn = () => {
    const m = syncSel.value as SyncMode;
    modeWarn.hidden = m !== "mirror_a_to_b" && m !== "two_way";
  };
  syncSel.addEventListener("change", updateModeWarn);
  updateModeWarn();
  const conflictSel = select(CONFLICTS.map((c) => ({ value: c, label: CONFLICT_LABEL[c] })));
  modal.appendChild(labeled(t("conflict_policy"), conflictSel));
  const deleteSel = select(DELETES.map((d) => ({ value: d, label: DELETE_LABEL[d] })));
  modal.appendChild(labeled(t("delete_policy"), deleteSel));
  const verifySel = select(VERIFIES.map((v) => ({ value: v, label: VERIFY_LABEL[v] })));
  modal.appendChild(labeled(t("verify_policy"), verifySel));

  const sym = document.createElement("input");
  sym.type = "checkbox";
  modal.appendChild(labeled(t("follow_symlinks"), sym));

  const rulesBox = document.createElement("div");
  rulesBox.className = "rules";
  const rules: ExcludeRule[] = DEFAULT_RULES.map((p) => ({ pattern: p, enabled: true }));
  for (const r of rules) rulesBox.appendChild(ruleRow(r));
  const addBtn = document.createElement("button");
  addBtn.className = "btn-secondary";
  addBtn.textContent = t("add_rule");
  addBtn.onclick = () => {
    const r = { pattern: "", enabled: true };
    rules.push(r);
    rulesBox.insertBefore(ruleRow(r), addBtn);
  };
  rulesBox.appendChild(addBtn);
  modal.appendChild(labeled(t("exclude_rules"), rulesBox));

  const actions = document.createElement("div");
  actions.className = "actions";
  const cancel = document.createElement("button");
  cancel.className = "btn-secondary";
  cancel.textContent = t("cancel");
  cancel.onclick = onClose;
  const save = document.createElement("button");
  save.className = "btn-primary";
  save.textContent = t("save");
  save.onclick = async () => {
    save.disabled = true;
    try {
      const input: ProfileInput = {
        name: nameInput.value.trim(),
        folder_a: folderA.value,
        folder_b: folderB.value,
        sync_mode: syncSel.value as SyncMode,
        conflict_policy: conflictSel.value as ConflictPolicy,
        delete_policy: deleteSel.value as DeletePolicy,
        verify_policy: verifySel.value as VerifyPolicy,
        follow_symlinks: sym.checked,
        exclude_rules: rules.filter((r) => r.pattern.trim() !== ""),
      };
      if (!input.name || !input.folder_a || !input.folder_b) {
        status.textContent = t("required");
        status.className = "validation error";
        save.disabled = false;
        return;
      }
      await api.profileCreate(input);
      onClose();
    } catch (e) {
      status.textContent = errorMessage(e);
      status.className = "validation error";
      save.disabled = false;
    }
  };
  actions.append(cancel, save);
  modal.appendChild(actions);

  overlay.appendChild(modal);
  overlay.onclick = (e) => { if (e.target === overlay) onClose(); };

  async function validate() {
    if (!folderA.value || !folderB.value) { status.textContent = ""; return; }
    status.textContent = t("validating");
    status.className = "validation";
    try {
      const v = await api.profileValidatePaths(folderA.value, folderB.value);
      if (!v.a_exists || !v.b_exists) {
        status.textContent = t("invalid");
        status.className = "validation error";
      } else if (v.nested) {
        status.textContent = t("nested_warning");
        status.className = "validation error";
      } else if (!v.a_readable || !v.b_readable || !v.a_writable || !v.b_writable) {
        status.textContent = t("permission_warning");
        status.className = "validation error";
      } else {
        status.textContent = t("ok");
        status.className = "validation ok";
      }
    } catch (e) {
      status.textContent = errorMessage(e);
      status.className = "validation error";
    }
  }

  return overlay;
}

// --- helpers ---

function labeled(label: string, control: HTMLElement): HTMLElement {
  const wrap = document.createElement("label");
  wrap.className = "form-row";
  const span = document.createElement("span");
  span.className = "form-label";
  span.textContent = label;
  wrap.append(span, control);
  return wrap;
}

function select(opts: { value: string; label: string }[]): HTMLSelectElement {
  const s = document.createElement("select");
  s.className = "field";
  for (const o of opts) {
    const op = document.createElement("option");
    op.value = o.value;
    op.textContent = o.label;
    s.appendChild(op);
  }
  return s;
}

function group(input: HTMLInputElement, button: HTMLElement): HTMLElement {
  const g = document.createElement("div");
  g.className = "input-group";
  g.append(input, button);
  return g;
}

function folderButton(onClick: () => void): HTMLElement {
  const b = document.createElement("button");
  b.className = "btn-secondary";
  b.textContent = t("choose");
  b.onclick = onClick;
  return b;
}

function ruleRow(rule: ExcludeRule): HTMLElement {
  const row = document.createElement("div");
  row.className = "rule-row";
  const input = document.createElement("input");
  input.type = "text";
  input.value = rule.pattern;
  input.className = "field";
  input.oninput = () => { rule.pattern = input.value; };
  const del = document.createElement("button");
  del.className = "btn-icon";
  del.textContent = "✕";
  del.onclick = () => row.remove();
  row.append(input, del);
  return row;
}
