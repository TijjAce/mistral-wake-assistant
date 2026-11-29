import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  getSpeechRecognition,
  type ChatMessage,
  type SpeechRecognitionLike,
} from "./types";

function $(id: string): HTMLElement {
  const el = document.getElementById(id);
  if (!el) throw new Error(`élément #${id} introuvable`);
  return el;
}

const statusEl = $("status") as HTMLSpanElement;
const apiBanner = $("api-banner") as HTMLDivElement;
const srBanner = $("sr-banner") as HTMLDivElement;
const logEl = $("log") as HTMLDivElement;
const wakeWordInput = $("wake-word") as HTMLInputElement;
const langSelect = $("lang") as HTMLSelectElement;
const modelInput = $("model") as HTMLInputElement;
const apiKeyInput = $("api-key") as HTMLInputElement;
const toggleWakeBtn = $("toggle-wake") as HTMLButtonElement;
const rustWakeBtn = $("rust-wake") as HTMLButtonElement;
const talkBtn = $("talk") as HTMLButtonElement;
const textForm = $("text-form") as HTMLFormElement;
const textInput = $("text-input") as HTMLInputElement;
const listeningEl = $("listening") as HTMLDivElement;

const SYSTEM_PROMPT =
  "Tu es un assistant vocal concis et utile. Réponds en français sauf si l'utilisateur demande une autre langue.";

let history: ChatMessage[] = [{ role: "system", content: SYSTEM_PROMPT }];
let wakeListener: SpeechRecognitionLike | null = null;
let wakeActive = false;
let questionRec: SpeechRecognitionLike | null = null;
let capturing = false;

function normalize(text: string): string {
  return text
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();
}

function setStatus(text: string, kind: "idle" | "ok" | "warn" | "err"): void {
  statusEl.textContent = text;
  statusEl.dataset.kind = kind;
}

function addBubble(role: "user" | "assistant", text: string): HTMLDivElement {
  const div = document.createElement("div");
  div.className = `bubble ${role}`;
  div.textContent = text;
  logEl.appendChild(div);
  logEl.scrollTop = logEl.scrollHeight;
  return div;
}

function speak(text: string): void {
  try {
    const synth = window.speechSynthesis;
    synth.cancel();
    const utterance = new SpeechSynthesisUtterance(text);
    utterance.lang = langSelect.value;
    synth.speak(utterance);
  } catch {
    // synthèse vocale indisponible : on ignore
  }
}

async function ask(question: string): Promise<void> {
  const q = question.trim();
  if (!q) return;
  addBubble("user", q);
  history.push({ role: "user", content: q });
  setStatus("Mistral réfléchit…", "warn");
  const bubble = addBubble("assistant", "…");
  try {
    const answer = await invoke<string>("mistral_chat", {
      messages: history,
      model: modelInput.value.trim() || null,
      temperature: 0.7,
      apiKey: apiKeyInput.value.trim() || null,
    });
    bubble.textContent = answer;
    history.push({ role: "assistant", content: answer });
    setStatus("Prêt", "ok");
    speak(answer);
  } catch (error) {
    const message = typeof error === "string" ? error : String(error);
    bubble.textContent = `Erreur : ${message}`;
    setStatus("Erreur API", "err");
  }
}

function startWakeListener(): void {
  const Ctor = getSpeechRecognition();
  if (!Ctor) {
    srBanner.hidden = false;
    setStatus("Reconnaissance vocale indisponible", "err");
    return;
  }
  wakeActive = true;
  toggleWakeBtn.textContent = "Désactiver le wake word";
  setStatus(`Écoute du wake word « ${wakeWordInput.value} »…`, "ok");
  const rec = new Ctor();
  rec.lang = langSelect.value;
  rec.continuous = true;
  rec.interimResults = true;
  rec.onresult = (ev) => {
    const wake = normalize(wakeWordInput.value);
    if (!wake) return;
    for (let i = 0; i < ev.results.length; i++) {
      const result = ev.results[i];
      if (result.isFinal && normalize(result[0]?.transcript ?? "").includes(wake)) {
        onWakeWordDetected();
        return;
      }
    }
  };
  rec.onend = () => {
    if (wakeActive) {
      try {
        rec.start();
      } catch {
        stopWakeListener();
      }
    }
  };
  rec.onerror = (ev) => {
    if (ev.error === "not-allowed" || ev.error === "service-not-allowed") {
      setStatus("Accès au micro refusé", "err");
      stopWakeListener();
    }
  };
  wakeListener = rec;
  try {
    rec.start();
  } catch {
    stopWakeListener();
  }
}

function stopWakeListener(): void {
  wakeActive = false;
  try {
    wakeListener?.stop();
  } catch {
    // déjà arrêté
  }
  wakeListener = null;
  toggleWakeBtn.textContent = "Activer le wake word";
  if (!capturing) setStatus("Prêt", "idle");
}

function onWakeWordDetected(): void {
  stopWakeListener();
  setStatus("Wake word détecté — posez votre question…", "warn");
  captureQuestion();
}

function captureQuestion(): void {
  const Ctor = getSpeechRecognition();
  if (!Ctor) {
    srBanner.hidden = false;
    return;
  }
  if (capturing) return;
  capturing = true;
  listeningEl.hidden = false;
  listeningEl.textContent = "Parlez…";
  const rec = new Ctor();
  rec.lang = langSelect.value;
  rec.continuous = false;
  rec.interimResults = true;
  let finalText = "";
  let interimText = "";
  rec.onresult = (ev) => {
    for (let i = 0; i < ev.results.length; i++) {
      const result = ev.results[i];
      const transcript = result[0]?.transcript ?? "";
      if (result.isFinal) {
        finalText += transcript;
      } else {
        interimText = transcript;
      }
    }
    listeningEl.textContent = (finalText + interimText).trim() || "Parlez…";
  };
  rec.onend = () => {
    const text = (finalText + interimText).trim();
    finishCapture();
    if (text) void ask(text);
  };
  rec.onerror = (ev) => {
    setStatus(`Erreur micro : ${ev.error}`, "err");
    finishCapture();
  };
  questionRec = rec;
  try {
    rec.start();
  } catch {
    finishCapture();
  }
}

function finishCapture(): void {
  capturing = false;
  try {
    questionRec?.stop();
  } catch {
    // déjà arrêté
  }
  questionRec = null;
  listeningEl.hidden = true;
  listeningEl.textContent = "";
}

toggleWakeBtn.addEventListener("click", () => {
  if (wakeActive) {
    stopWakeListener();
  } else {
    startWakeListener();
  }
});

rustWakeBtn.addEventListener("click", async () => {
  try {
    await invoke("start_wake_word_listener", {
      keywords: wakeWordInput.value.trim() || "hey mistral",
    });
    setStatus("Wake word local (Rust/sherpa-onnx) actif", "ok");
  } catch (error) {
    srBanner.hidden = false;
    setStatus(typeof error === "string" ? error : String(error), "err");
  }
});

void listen<string>("wake-word-detected", (ev) => {
  if (getSpeechRecognition()) {
    onWakeWordDetected();
  } else {
    srBanner.hidden = false;
    setStatus(`Wake word « ${ev.payload} » détecté — écrivez votre question`, "warn");
    textInput.focus();
  }
});

talkBtn.addEventListener("pointerdown", (ev) => {
  ev.preventDefault();
  captureQuestion();
});

const stopTalk = (): void => {
  if (capturing) {
    try {
      questionRec?.stop();
    } catch {
      // ignore
    }
  }
};
talkBtn.addEventListener("pointerup", stopTalk);
talkBtn.addEventListener("pointerleave", stopTalk);

textForm.addEventListener("submit", (ev) => {
  ev.preventDefault();
  const q = textInput.value;
  textInput.value = "";
  void ask(q);
});

let envKeyPresent = false;

async function checkApiKey(): Promise<void> {
  try {
    envKeyPresent = await invoke<boolean>("api_key_status");
  } catch {
    envKeyPresent = false;
  }
  updateApiBanner();
}

function updateApiBanner(): void {
  apiBanner.hidden = envKeyPresent || apiKeyInput.value.trim() !== "";
}

apiKeyInput.addEventListener("input", updateApiBanner);

void checkApiKey();
setStatus("Prêt", "idle");
