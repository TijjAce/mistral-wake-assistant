# Mistral Wake Assistant

Application desktop **Tauri v2** (backend **Rust** + frontend **TypeScript/Vite**) :
un assistant vocal qui écoute un **wake word**, transcrit votre question et
l'envoie à l'API **Mistral Small** (`mistral-small-latest`), puis lit la réponse à voix haute.

```
┌──────────────┐   wake word / bouton / texte   ┌──────────────┐   HTTPS    ┌─────────────────┐
│  Frontend TS │ ─────────────────────────────▶ │  Backend     │ ─────────▶ │ api.mistral.ai  │
│  (WebView)   │ ◀──────── invoke("mistral_chat")│  Rust/reqwest│ ◀───────── │  (Mistral Small)│
└──────────────┘                                └──────────────┘            └─────────────────┘
```

## Prérequis

- [Rust](https://rustup.rs) (stable) et Node.js ≥ 18
- Dépendances système Tauri :
  - **Linux (Debian/Ubuntu)** : `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libsoup-3.0-dev pkg-config build-essential`
  - **macOS** : `xcode-select --install`
  - **Windows** : WebView2 (installé par défaut sur Windows 11)

## Configuration (obligatoire)

La clé API n'est **jamais** écrite dans le code ni dans le dépôt. Exportez-la dans
votre terminal avant chaque lancement :

```bash
export MISTRAL_API_KEY="votre-cle-ici"   # clé obtenue sur https://console.mistral.ai
```

## Lancer en développement

```bash
cd mistral-wake-assistant
npm install
npm run tauri dev
```

## Compiler un exécutable / installeur

```bash
npm run tauri build
```

Les artefacts sont dans `src-tauri/target/release/bundle/` (`.deb`, `.AppImage`,
`.msi`/NSIS, `.dmg`, `.app` selon la plateforme).

## Utilisation

1. Lancez l'app avec `MISTRAL_API_KEY` définie (une bannière vous prévient sinon).
2. Cliquez sur **« Activer le wake word »** (wake word par défaut : `hey mistral`,
   modifiable dans le champ dédié), dites le wake word à voix haute, puis posez
   votre question : elle est transcrite, envoyée à Mistral Small et lue à voix haute.
3. Alternative : maintenez **🎤 « Maintenir pour parler »** ou écrivez dans le
   champ en bas.

## Sleep word et agent web

- **Sleep word** (champ « Mot de fin », défaut « merci ») : pendant la capture de
  la question, dire le sleep word **coupe la question juste avant** et l'envoie
  immédiatement. Sans sleep word, la question se termine toute seule après
  ~3,5 s de silence (watchdog), avec un maximum de 30 s.
- **Agent web** : case « Recherche web » (desktop) / « Web » (Android) → la
  requête part vers un **agent Mistral équipé de l'outil `web_search`**
  (API `/v1/agents` + `/v1/agents/completions`, agent mis en cache en mémoire) :
  idéal pour « combien coûte … », « prix du … », actualités… Les sources (URL)
  sont citées dans la réponse, lue à voix haute.
- **Wake word** : détection en continu, insensible à la casse/aux accents/à la
  ponctuation, avec **bip sonore** de confirmation avant la capture de question.

## Wake word : deux mécanismes

- **Par défaut (Windows/macOS)** : la Web Speech API de la WebView fait la
  détection du wake word en continu et la transcription. Aucun service externe
  supplémentaire requis.
- **Linux / WebKitGTK** (où `SpeechRecognition` n'existe pas) : compilez avec la
  feature `wake-word` qui fait la détection localement en Rust — micro via `cpal`
  + wake word via [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) (`KeywordSpotter`) :

  ```bash
  sudo apt install libasound2-dev                 # requis par cpal
  # téléchargez un modèle KWS sherpa-onnx (encoder/decoder/joiner/tokens.txt)
  export SHERPA_KWS_MODEL_DIR="/chemin/vers/le/modele-kws"
  npm run tauri dev -- --features wake-word
  ```

  Cliquez ensuite sur **« Wake word local (Rust) »** : le backend émet
  l'événement `wake-word-detected` vers le frontend dès que le wake word est
  entendu. Sans cette feature sous Linux, le champ texte fonctionne toujours.

## Version Android (APK)

Le dossier `android/` contient l'application Android (Kotlin) : même principe
(champ clé API, wake word via `SpeechRecognizer`, push-to-talk, TTS, appels
Mistral Small en **HTTPS uniquement** — `usesCleartextTraffic="false"` +
`network_security_config` interdisent le clair sur le réseau).

Compiler l'APK :

```bash
# avec Android Studio : ouvrir le dossier android/ → Build → Build APK
# ou en ligne de commande (JDK 17 + SDK Android installés) :
cd android
./gradlew assembleDebug     # APK de test (signé debug)
./gradlew assembleRelease   # APK de release (créer d'abord une keystore, voir doc Android)
```

L'APK est produit dans `android/app/build/outputs/apk/`. La clé API se saisit
dans l'app au lancement (mémoire seule, jamais écrite sur disque).

## Structure

```
mistral-wake-assistant/
├── android/                    # app Android (Kotlin) → APK
│   └── app/src/main/java/.../MainActivity.kt, MistralClient.kt
├── index.html                  # coquille de l'UI
├── src/
│   ├── main.ts                 # logique UI : wake word, dictée, TTS, chat
│   ├── types.ts                # types SpeechRecognition (API non standard)
│   └── style.css
├── src-tauri/
│   ├── tauri.conf.json         # config Tauri v2 (fenêtre, CSP, bundle)
│   ├── capabilities/default.json
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs              # commandes Tauri exposées au frontend
│       ├── main.rs
│       ├── mistral.rs          # client API Mistral (reqwest), clé via env
│       ├── kws.rs              # feature `wake-word` : détecteur sherpa-onnx
│       └── wake.rs             # feature `wake-word` : capture micro cpal + événements
└── scripts/gen-icons.mjs       # génère les icônes (npm run icons), exécuté automatiquement avant chaque build
```

## Commandes exposées au frontend

| Commande Rust | Rôle |
| --- | --- |
| `mistral_chat(messages, model?, temperature?, max_tokens?, api_key?)` | POST `/v1/chat/completions` sur `api.mistral.ai` (HTTPS uniquement), renvoie le texte de la réponse ; `api_key` = champ de l'app, sinon `MISTRAL_API_KEY` |
| `api_key_status()` | `true` si `MISTRAL_API_KEY` est définie |
| `start_wake_word_listener(keywords)` (feature `wake-word`) | démarre la détection micro locale (cpal + sherpa-onnx), émet `wake-word-detected` |

## Sécurité

- **La clé API ne transite jamais en clair sur le réseau** : l'endpoint
  `https://api.mistral.ai` est vérifié **en HTTPS à la compilation** (`const _`
  dans `mistral.rs`) et la clé n'est envoyée que comme bearer token sur cette
  connexion TLS, via le backend Rust.
- Saisie de la clé dans l'app (champ mot de passe) ou via `MISTRAL_API_KEY` ;
  la clé reste **en mémoire uniquement** : jamais écrite sur disque, jamais
  journalisée, jamais dans le dépôt (`.env` est ignoré par git).
- CSP restrictif dans `tauri.conf.json` : le frontend ne peut pas appeler
  directement `api.mistral.ai` (`connect-src` limité à l'IPC Tauri) ; tout passe
  par le backend Rust.
- En production, limitez la clé Mistral (quotas, IP, domaine) sur la console.
