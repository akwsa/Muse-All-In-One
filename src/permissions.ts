// Izin mikrofon dan kamera. Permintaan diantre, supaya tidak hilang atau menimpa dialog lain.

import * as api from "./api";
import type { MediaPermissionRequest } from "./api";
import { avatar } from "./creature";
import { openDialog, whenIdle } from "./dialogs";
import { MEDIA_WORDS } from "./privacy";
import { findAccount, render, showToast } from "./ui";

const waiting = new Set<string>();

export function askPermission(request: MediaPermissionRequest): void {
  const id = `${request.accountId}|${request.host}|${request.kind}`;
  if (waiting.has(id)) return;
  waiting.add(id);
  whenIdle(async () => {
    const account = findAccount(request.accountId);
    if (!account) return void waiting.delete(id);
    const what = MEDIA_WORDS[request.kind].toLowerCase();
    await openDialog({
      title: `Izinkan ${what}?`,
      art: avatar(account, "puzzled", "large"),
      body: `${request.host} di akun ${request.accountName} ingin memakai ${what}.`,
      confirm: "",
      choices: [
        { value: "once", label: "Izinkan sekali", primary: true },
        { value: "always", label: "Selalu izinkan" },
        { value: "block", label: "Blokir" },
      ],
      cancelled: () => waiting.delete(id),
      run: async ({ choice }) => {
        const decision = choice as "once" | "always" | "block";
        render(await api.setMediaPermission(request.accountId, request.host, request.kind, decision));
        waiting.delete(id);
        if (decision === "block") {
          showToast(`${MEDIA_WORDS[request.kind]} diblokir untuk ${request.accountName}.`);
        } else {
          showToast(
            `${MEDIA_WORDS[request.kind]} diizinkan untuk ${request.accountName}.`,
            `Tekan tombol ${what} di halaman sekali lagi.${decision === "once" ? " Izin berlaku 5 menit." : ""}`,
          );
        }
      },
    });
  });
}
