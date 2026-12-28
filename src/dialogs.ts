// Dialog aplikasi. Halaman Muse selalu di atas UI, jadi disembunyikan dulu.

import { setModalOpen } from "./api";
import { byId, el } from "./dom";

export interface Field {
  name: string;
  label: string;
  value?: string;
  /** Tanpa jenis: isian satu baris. */
  type?: "textarea" | "select" | "password";
  /** Untuk select: pasangan [nilai, teks]. */
  options?: [string, string][];
  maxLength?: number;
  optional?: boolean;
  /** Isinya rahasia: kotaknya dikosongkan setelah dikirim atau ditutup. */
  secret?: boolean;
  /** Peringatan di bawah kotak yang berubah selagi diketik; tidak melarang. */
  advise?(value: string): string | null;
}

/** Kotak password dengan tombol lihat. */
export function peekable(input: HTMLInputElement): HTMLElement {
  const button = el("button", { type: "button", className: "btn peek", textContent: "Lihat" });
  button.setAttribute("aria-pressed", "false");
  button.setAttribute("aria-label", "Lihat password");
  button.onclick = () => {
    const show = input.type === "password";
    input.type = show ? "text" : "password";
    button.textContent = show ? "Tutup" : "Lihat";
    button.setAttribute("aria-pressed", String(show));
  };
  return el("span", { className: "secret" }, input, button);
}

/** Satu baris isian dialog. */
function row(field: Field, input: ReturnType<typeof control>): Node {
  const label = el("span", { textContent: field.label });
  if (field.type !== "password") return el("label", {}, label, input);
  // Tombol lihat tidak boleh di dalam <label>, supaya nama kotaknya tetap bersih.
  input.id = `field-${field.name}`;
  const warning = el("p", { className: "warn-box", hidden: true });
  warning.setAttribute("role", "status");
  input.addEventListener("input", () => {
    const text = field.advise?.(input.value) ?? "";
    warning.hidden = !text;
    if (warning.textContent !== text) warning.textContent = text;
  });
  return el(
    "div",
    { className: "field" },
    el("label", { htmlFor: input.id }, label),
    peekable(input as HTMLInputElement),
    field.advise ? warning : null,
  );
}

/** Hasil run: langkah lanjutan yang dijalankan sesudah dialog tertutup. */
type Next = void | (() => void);

interface Options {
  title: string;
  art?: HTMLElement;
  body?: string;
  extra?: Node[];
  fields?: Field[];
  confirm: string;
  danger?: boolean;
  /** Beberapa tombol sebagai ganti Batal dan confirm; nilainya masuk ke values.choice. */
  choices?: { value: string; label: string; primary?: boolean }[];
  run(values: Record<string, string>): Promise<Next>;
  cancelled?(): void;
  cancelLabel?: string;
  /** Teks tombol selama run berjalan. */
  busyLabel?: string;
  /** true: isi dialog sudah tidak berlaku, tutup. Diperiksa tiap keadaan berubah. */
  stale?(): boolean;
  /** Dipanggil sesudah dialog tertutup, lewat jalan apa pun. */
  closed?(): void;
  /** Boleh tampil di atas layar kunci. */
  onLock?: boolean;
  /** Diperiksa sebelum kotak dikosongkan; hasilnya pesan, atau null kalau boleh lanjut. */
  check?(values: Record<string, string>): string | null;
  /** Tombol confirm baru aktif kalau ini true. Diperiksa tiap isian berubah. */
  ready?(values: Record<string, string>): boolean;
}

/** Dialog berbahaya belum menerima konfirmasi selama ini, supaya klik ganda tidak tembus. */
const DANGER_DELAY_MS = 600;

export const errorText = (error: unknown) => (error instanceof Error ? error.message : String(error));

// Halaman Muse disembunyikan selama ada dialog atau halaman aplikasi di area kanan.
let covered = false;
let opening = false;
let locked = false;
const syncModal = () =>
  setModalOpen(locked || covered || opening || byId<HTMLDialogElement>("dialog").open).catch(() => {});

export function setPageCovered(value: boolean): Promise<void> {
  covered = value;
  return syncModal();
}

let shown: Options | null = null;
let running = false;

export function closeStaleDialog(): void {
  const dialog = byId<HTMLDialogElement>("dialog");
  if (dialog.open && !running && shown?.stale?.()) dialog.close();
}

// Dialog yang datang dari kejadian menunggu giliran, tidak menimpa yang terbuka.
const queue: (() => unknown)[] = [];
const busy = () => locked || opening || byId<HTMLDialogElement>("dialog").open;

/** Saat terkunci dialog yang terbuka ditutup, dan yang antre menunggu sampai dibuka lagi. */
export function setLocked(value: boolean): void {
  if (locked === value) return;
  locked = value;
  const dialog = byId<HTMLDialogElement>("dialog");
  if (dialog.open) {
    running = false;
    shown?.cancelled?.();
    dialog.close();
  }
  // Isi dialog lama (bisa memuat nama akun) tidak disisakan.
  dialog.replaceChildren();
  void syncModal();
  if (!value) window.setTimeout(pump);
}

function pump(): void {
  while (queue.length && !busy()) void queue.shift()!();
}

export function whenIdle(task: () => unknown): void {
  queue.push(task);
  pump();
}

byId("dialog").addEventListener("close", () => window.setTimeout(pump));

function control(field: Field): HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement {
  if (field.type === "select") {
    const select = el(
      "select",
      { name: field.name, required: true },
      el("option", { value: "", textContent: "Pilih…", disabled: true }),
      ...(field.options ?? []).map(([value, textContent]) => el("option", { value, textContent })),
    );
    select.value = field.value ?? "";
    return select;
  }
  const props = { name: field.name, value: field.value ?? "", maxLength: field.maxLength ?? 80, required: !field.optional };
  if (field.type === "textarea") {
    const area = el("textarea", { ...props, rows: 5, spellcheck: false });
    area.setAttribute("autocomplete", "off");
    return area;
  }
  if (field.type === "password") {
    const input = el("input", { ...props, type: "password", maxLength: field.maxLength ?? 128 });
    input.setAttribute("autocomplete", "off");
    return input;
  }
  return el("input", { ...props, type: "text", autocomplete: "off" });
}

export async function openDialog(options: Options): Promise<void> {
  const dialog = byId<HTMLDialogElement>("dialog");
  if (dialog.open || opening || (locked && !options.onLock)) return;
  opening = true;

  const from = (document.activeElement as HTMLElement | null)?.dataset.focus;
  const controls = (options.fields ?? []).map((field) => [field, control(field)] as const);
  const failure = el("div", { className: "failure", hidden: true });
  failure.setAttribute("role", "alert");
  const wipe = () => {
    for (const [field, input] of controls) if (field.secret || field.type === "password") input.value = "";
  };
  const giveUp = () => {
    wipe();
    dialog.close();
    options.cancelled?.();
  };
  const cancel = el("button", { type: "button", className: "btn", textContent: options.cancelLabel ?? "Batal", onclick: giveUp });
  const confirm = el("button", {
    type: "submit",
    className: options.danger ? "btn danger" : "btn primary",
    textContent: options.confirm,
  });

  // Spasi di password ikut dihitung.
  const read = (field: Field, input: ReturnType<typeof control>) =>
    field.type === "password" ? input.value : input.value.trim();
  const arm = () => {
    if (options.ready) confirm.disabled = !options.ready(Object.fromEntries(controls.map(([f, i]) => [f.name, read(f, i)])));
  };
  let shownAt = 0;

  const form = el(
    "form",
    {
      oninput: arm,
      onsubmit: async (event: SubmitEvent) => {
        event.preventDefault();
        if (options.danger && performance.now() - shownAt < DANGER_DELAY_MS) return;
        if (confirm.disabled) return;
        const values: Record<string, string> = {};
        for (const [field, input] of controls) {
          values[field.name] = read(field, input);
          if (!values[field.name] && !field.optional) {
            input.value = "";
            input.reportValidity();
            return;
          }
        }
        for (const radio of form.querySelectorAll<HTMLInputElement>("input[type=radio]:checked")) {
          values[radio.name] = radio.value;
        }
        if (options.choices) values.choice = (event.submitter as HTMLButtonElement).value;
        const wrong = options.check?.(values);
        if (wrong) {
          failure.hidden = false;
          failure.textContent = wrong;
          return;
        }
        wipe();
        const buttons = form.querySelectorAll<HTMLButtonElement>(".actions button");
        buttons.forEach((b) => (b.disabled = true));
        running = true;
        if (options.busyLabel) confirm.textContent = options.busyLabel;
        failure.hidden = true;
        try {
          const next = await options.run(values);
          // Ditutup paksa (terkunci) selagi berjalan: jangan sentuh dialog lain.
          if (dialog.firstChild !== form) return;
          running = false;
          dialog.close();
          next?.();
        } catch (error) {
          if (dialog.firstChild !== form) return;
          running = false;
          confirm.textContent = options.confirm;
          buttons.forEach((b) => (b.disabled = false));
          arm();
          failure.hidden = false;
          // Tombol yang dimatikan kehilangan fokus; kembalikan ke yang aman.
          // Password sudah dikosongkan: kembali ke kotak pertama supaya bisa diketik lagi.
          const first = controls[0];
          if (first?.[0].type === "password") first[1].focus();
          else if (!options.choices) cancel.focus();
          failure.textContent = `Tidak berhasil. ${errorText(error)}`;
        }
      },
    },
    options.art ?? null,
    el("h2", { id: "dialog-title", textContent: options.title }),
    options.body ? el("p", { textContent: options.body }) : null,
    ...(options.extra ?? []),
    ...controls.map(([field, input]) => row(field, input)),
    failure,
    el(
      "div",
      { className: "actions" },
      ...(options.choices
        ? options.choices.map((c) =>
            el("button", { type: "submit", value: c.value, textContent: c.label, className: c.primary ? "btn primary" : "btn" }),
          )
        : [cancel, confirm]),
    ),
  );

  arm();
  dialog.replaceChildren(form);
  // Enter yang ditahan tidak boleh ikut menekan tombol di dialog berbahaya.
  dialog.onkeydown = (event) => {
    if (options.danger && event.key === "Enter" && event.repeat) event.preventDefault();
  };
  dialog.oncancel = (event) => {
    event.preventDefault();
    if (!running) giveUp();
  };
  shown = options;
  dialog.onclose = () => {
    wipe();
    options.closed?.();
    void syncModal();
    // Tombol asal mungkin sudah digambar ulang; cari lagi supaya fokus tidak hilang.
    if (from && !dialog.open) document.querySelector<HTMLElement>(`[data-focus="${CSS.escape(from)}"]`)?.focus({ preventScroll: true });
  };
  await syncModal();
  opening = false;
  if (locked && !options.onLock) {
    options.cancelled?.();
    return void syncModal();
  }
  dialog.showModal();
  shownAt = performance.now();
  // Keadaan bisa berubah selagi halaman Muse disembunyikan.
  closeStaleDialog();
  const first = controls[0]?.[1];
  if (options.choices) {
    // Fokus di judul: Enter yang sedang diketik tidak boleh memberi izin.
    const heading = byId("dialog-title");
    heading.tabIndex = -1;
    heading.focus();
  } else if (first) {
    first.focus();
    if (first instanceof HTMLInputElement) first.select();
  }
  // Untuk hapus dan konfirmasi lain, Enter tidak boleh langsung menjalankan aksi.
  else cancel.focus();
}
