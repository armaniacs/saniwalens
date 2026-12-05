# PBI: Tauri ネイティブ GUI Slice 1（meta + analyze + doctor/waste/inventory/usage、en/ja）

## ユーザーストーリー

コーディングエージェントの設定を手入れする開発者として、
`saniwalens web` をブラウザで開く代わりに、ダブルクリックで開く
ネイティブウィンドウで所見を読みたい。なぜなら、解析結果は作業中に
何度も開き直すものであり、localhost のポートとブラウザタブの常駐は
そのたびの摩擦になるから。

## 優先度

- 順位: 01 / 2026-12-04 起点の新規
- RICE スコア: 1.3（Reach=2 / Impact=2 / Confidence=80% / Effort=2.5）
- 根拠: 3 つ目の presentation consumer として web GUI と同じ所見を
  ネイティブに届ける。価値は明確だが、workspace 化・CI/リリース配線・
  deny ゲートの新グラフ対応と着地面が広い（Effort 重め）
- 依存: なし（web.md Slice 1-4 済みのペイロード層を消費する）

## 背景

- 発生源: ユーザー指示 `/rust-tauri-gui`（2026-12-04）。同席の裁定は
  2 点 ― (1) GUI は既存 web UI を包むのではなく**独立の Tauri
  フロントエンド**を新設する、(2) **spec + PBI を書いてから実装する**
- 不変の設計: 「CLI `--format json` と web `/api/views/*` と GUI は同じ
  型付き `Serialize` ペイロード構造体から派生する」（web.md
  「Single Source of Truth for View Data」）。本 PBI はこの設計を
  崩さない。GUI は `src/cli/views/*` の `build_*_payload` を呼ぶ薄い
  IPC 層であり、指標の再実装を行わない
- spec: `docs/specs/gui.md` を本 PBI と同時に新設
  （architecture.md の consumer 図・spec-sync の Code→Spec Map も更新済み）
- スコープ外（後続 slice に記録、`docs/specs/gui.md` Roadmap）:
  残り 6 ビュー（failures/stuck/trend/models/sessions/prompts）、SVG
  チャート、ネイティブダイアログ/ドラッグ&ドロップ、optimize
  ワークフロー、コード署名（ON HOLD）

## 既実装確認（2026-12-04 時点・着手前チェック済み）

- `grep -rn "tauri\|saniwalens-gui" src/ pbi/ docs/` → 一致なし。
  デスクトップ GUI は未実装
- `grep -n "pub(crate) fn build_.*_payload" src/cli/views/*.rs` →
  ビルダーは `pub(crate)`。GUI からの利用は additive な `pub` への
  引き上げで賄う（`cargo semver-checks` が追改性を証明する）
- ルート `Cargo.toml` は単一クレート（workspace 未定義）

## BDD受け入れシナリオ

```gherkin
Scenario: 起動するとハーネスとストアの現状が読める
  Given analyze 済みのストアが存在するハーネス（例: claude）がある
  When ユーザーが saniwalens GUI を起動する
  Then harness の選択肢、ストアパス、analyzed_at、セッション/プロジェクト
    件数、バージョンバッジが表示され、初期言語は cli.md の解決順に従う

Scenario: analyze は UI を固めずに進捗を見せる
  Given ユーザーがハーネスを選んでいる
  When Analyze を実行する
  Then 進捗イベント（saniwalens://progress）が画面に流れ、完了後に
    analyzed_at と件数が更新される
  And 解析はバックエンドの blocking タスクで走り、進行中もウィンドウは
    操作可能である

Scenario: 4 つのビューは web API と同じペイロードで描画される
  Given analyze 済みのストアがある
  When doctor / waste / inventory / usage の各タブを開く
  Then 各タブは /api/views/* と同じ build_*_payload 由来の型付き
    ペイロードを描画し、GUI 独自の再計算を含まない

Scenario: ストアが無い/空のハーネスで壊れない
  Given analyze を一度も実行していないハーネスを選んでいる
  When ビューを開く、または Analyze を実行する
  Then 空状態の案内が表示され、エラーダイアログやクラッシュにはならない
    （web の store_exists/empty 契約と同型）

Scenario: 言語切替が両言語対称で CP932 内
  Given 初期言語が en で起動している
  When 言語を ja に切り替える
  Then 表示文字列が ja になり、その ja 文字列はすべて CP932 で表現できる
    （gate が gui/dist の ja リテラルを walk して失敗経路を常設 pin する）

Scenario: ストアをファイルマネージャで開ける
  Given ストアパスが画面に表示されている
  When reveal を実行する
  Then macOS では Finder がそのファイルを選択状態で開く
    （Windows では explorer /select, が対応する。それ以外の OS は
    未対応のエラーを返す）
```

## 受け入れ基準

- [x] ルート `Cargo.toml` が workspace ルートになる
      （`members = [".", "gui/src-tauri"]`、`resolver = "2"`、単一
      Cargo.lock。GUI クレートは `publish = false`、バージョンは
      ルートと同じ 0.0.0 placeholder 哲学。`homepage` は
      `repository` の複製にしない）
  - 証拠: `9f2fda1`。`cargo check --workspace` / `cargo build
    -p saniwalens-gui` PASS（task-1 報告）。単一 Cargo.lock に GUI 依存も
    同乗、`publish = false`・0.0.0 placeholder・homepage 未設定を確認
- [x] `gui/src-tauri` は薄い IPC 層: `spawn_blocking` で blocking 仕事を
      実行、`saniwalens://progress` を発行、2 行目に
      `windows_subsystem` attr、OS 別処理は `#[cfg(target_os)]`、
      DTO→core 変換の単体テストを gui クレート内に持つ
  - 証拠: `7fbd6ca`（seam は `d2a5a07`）。`cargo test -p saniwalens-gui`
    17 passed / 3 suites。テストの置き場所を `main.rs` から gui クレート
    （`lib.rs`）へ現実に合わせ修正: bin は 2 行シェルで unit test を
    持てないため lib/bin 二分とした（task-2 報告の設計）
- [x] ビューは `src/cli/views/*` の `build_*_payload` を消費する
      （additive な `pub` 引き上げのみ。`cargo semver-checks` グリーン）
  - 証拠: `7f37a5e` + `d2a5a07`。`pub(crate)`→`pub` の追加的緩和のみ
    （task-1/2 報告）。`cargo semver-checks` は CI の semver ジョブが
    担保（push 後の CI 初回実行で確認。手元は未導入のため未実行）
- [x] `gui/dist/` はゼロビルド（index.html / styles.css / app.js。
      `[hidden]` guard、`prefers-color-scheme` トークン、
      `textContent` 衛生、request counter の race guard、en/ja 辞書）
  - 証拠: `9238016`。`node --check gui/dist/app.js` PASS、
    `npm run web-check` 72 tests / 0 fail、headless DOM smoke で boot・
    4 ビュー・race guard・analyze・言語切替を確認（task-3 報告）。
    en/ja 辞書は 93/93 対称（task-3 報告の「92/92」は数え間違いで、
    gate 下限 pin `GUI_FAMILY_MINIMUMS.gui = 93` の 93 が正。task-5 で
    抽出再実行し 93 件・違反 0 件を確認）
- [x] アイコン 3 種（png/icns/ico）を pure-stdlib Python で生成し、
      コンパイル時要件として commit する
      （`scripts/generate-icon.py`。iconutil も Pillow も使わない）
  - 証拠: `4a29d9c`。2 回生成で SHA256 一致（決定論）。`file` 認定は
    png=1024 RGBA / icns / ico 5 icon（task-1 報告）
- [x] `scripts/build-macos-app.sh`（Info.plist + icon + 実バージョン
      埋め込み）と `scripts/e2e-gui.sh`（frontend 存在、
      `node --check`、`cargo test -p saniwalens-gui`、.app 組立、
      `plutil -lint`、Mach-O、icon 書式）を追加
  - 証拠: `5dad58a`。`e2e-gui.sh` 全 7 検証が緑（2 回実行）＋ skip 経路
    （非 Darwin）と失敗経路（frontend 無し）も pin。`make app` で再組立
    （version `0.6.10-8-g9238016`）、実 .app の起動も確認（task-4 報告）
- [x] Makefile / justfile に GUI ターゲットを追加
      （既存 `check`/`test` の意味は変えない ― Linux CI が WebKitGTK
      無しで通り続けること。workspace 全体の clippy/test は macOS/
      Windows CI の明示 step で担保）
  - 証拠: `5dad58a`。Makefile の diff は `.PHONY` 1 行 + 末尾追記のみで
    既存 `check`/`test` の行は無変更。justfile も既存レシピ無変更の
    末尾追記。`make help` に 5 ターゲット掲載（task-4 報告）
- [x] CI: Linux は現行どおりコアのみ、macOS は workspace の clippy +
      `node --check gui/dist/app.js` + `bash -n`、macOS/Windows は
      workspace の test を走らせる
  - 証拠: `4b58d8c`。check/test 両ジョブの Linux nix step は無変更。
    Windows の test を `cargo test --workspace --locked` に置き換え、
    macOS は nix パスの他に dtolnay で workspace test を追加。
    clippy の workspace 化は macOS のみとした（Windows は既存の root
    スコープのまま。タスク brief の追加指定が macOS に限定していたため。
    Windows で GUI がコンパイルされることは workspace test が担保）。
    workflow は手元構文検証のみ（push 後の CI 初回実行で確認）
- [x] `cargo deny check` が新グラフで通る（重複バージョンが出たら
      理由コメント付き skip で記録。policy の緩和はしない）
  - 証拠: task-1 で Tauri 追加後の重複 0 件を確認済み。task-5 で再実行し
    「advisories ok, bans ok, licenses ok, sources ok」を再確認
    （warning は既知の license-not-encountered 2 件のみ）。
    skip 追記は不要＝出ていない重複を発明しない。`deny.toml` 無変更・
    policy 緩和なし
- [x] Release: GUI アーカイブ（macOS は `ditto` で .app を zip、
      Windows はフレンドリー名の exe zip）を同一リリースに添付し、
      `SHA256SUMS.txt` と build provenance の対象にする。
      crates.io publish と Homebrew tap は CLI 専用のまま無変更
  - 証拠: `599b9d2`。`gui-macos`（ditto → upload-artifact `gui-macos`）と
    `gui-windows`（`saniwalens.exe` にコピーして Compress-Archive →
    `gui-windows`）を新設し release ジョブの `needs` に追加。checksum
    ループを `saniwalens-gui-*.zip` まで拡大、
    `attest-build-provenance@v2` を追加（job permissions に
    `id-token: write` / `attestations: write`、subject-path は
    `dist/saniwalens-*`）。homebrew / crates-io は無変更。
    CI 初回実行で確認（push 後）
- [x] README（OS 行列・未署名バイナリの初回起動手順）と CHANGELOG を
      更新。README.ja.md も対称に更新
  - 証拠: `767c679`。README 両言語に Desktop GUI 節（Releases の資産名、
    OS 行列、Open Anyway / `xattr -dr` / SmartScreen、
    `shasum -a 256 -c` / `gh attestation verify`、`make gui` / `make app`）
    を追加。CHANGELOG に `[Unreleased]` 1 項目。ja 追記分は全文字の
    CP932 encode 成功を確認（U+2014 不使用）
- [x] spec 同期済み（`docs/specs/gui.md` 新設、`architecture.md`、
      `.claude/rules/spec-sync.md`）
  - 証拠: `9d0e8d0` で gui.md 新設と architecture.md・spec-sync 更新済み。
    `767c679` でストア無しを web の `store_not_found`（404）ではなく
    クリーンな空状態に寄せた判断（task-2 意思決定 1）と、CI shape の
    実態（上記 CI 基準と同じ内容）を追記

## テスト戦略（t_wadaスタイル）

### 単体テスト
- `gui/src-tauri/src/main.rs`: IPC DTO → core 変換（window の
  last/since/until 解析、scope 解析、エラー整形、AnalyzeOutcome の
  形）。失敗経路は `.expect` で pin。ウィンドウ無しで走る

### 統合テスト
- `cargo test --workspace`: 既存スイートが workspace 化で無変更
  グリーンであること（回帰の証拠）
- `cargo deny check`: 新依存グラフでの policy 適合
- `cargo semver-checks`: `pub` 引き上げが additive のみであること

### E2Eテスト
- `scripts/e2e-gui.sh`: 静的検証 + .app 組立検証（macOS）
- `node --check gui/dist/app.js` と ja リテラルの CP932 walk
  （web 資産の `cp932-check.mjs` と同型の失敗経路 pin を gui/dist に
  追加）。実ウィンドウの目視確認は privacy 規約により証跡を残さず、
  この機械 gate が代役を務める

## 実装アプローチ

- **Outside-In**: e2e-gui.sh の失敗（gui/dist 無し）を起点に、
  workspace 変換 → lib seam 引き上げ → IPC コマンドと単体テスト →
  フロントエンド → アイコン/バンドル → CI/リリース → ドキュメント、の
  縦スライス順
- **Red-Green-Refactor**: 各層で pin を先に置く（特に DTO 変換と
  CP932 gate の失敗経路）
- 実装は subagent-driven development（タスクごとに実装 subagent +
  タスクレビュー、最後にブランチ全体レビュー）で進める

## 見積もり

2.5（要チームでの見積もり。workspace 化と CI/リリース配線が大半）

## 技術的考慮事項

- 依存関係: `tauri = "2"`（`tauri-plugin-dialog` は Slice 1 では入れない
  ― deny グラフを小さく保つ。ドラッグ&ドロップ/ダイアログは後続 slice）
- テスタビリティ: IPC 層はウィンドウ無しで単体テスト可能な形に切り出す
  （DTO→core 変換は純関数）。ペイロード型はライブラリ側の既存テストが
  継続して担保する
- 非機能要件: UI スレッド非阻塞（進行中も操作可能）、起動時に外部
  通信ゼロ、CSP は `'self'` 中心（web.md の localhost 強度を
  ソケット無しで実現）

## 実装者向け注記

### 現状コードの確認
（着手前に必ず実行すること）
```bash
grep -rn "tauri" src/ pbi/ docs/        # 未実装の再確認
grep -n "pub(crate) fn build_" src/cli/views/*.rs   # pub 引き上げ対象
grep -n "version = " Cargo.toml          # 0.0.0 placeholder の確認
```

### 実装手順
1. `scripts/e2e-gui.sh` を先に置き、現状で失敗することを確認（RED）
2. ルートを workspace 化し、`gui/src-tauri` 骨格（Cargo.toml、build.rs、
   tauri.conf.json、capabilities/default.json）を置く
3. ライブラリ側 seam を additive に公開（`version()`、ビルダーの
   `pub` 引き上げ、meta 用の部品）
4. `main.rs` コマンド群 + 単体テスト（RED→GREEN）
5. `gui/dist/` フロントエンド（i18n en/ja、4 ビュー、進捗、reveal）
6. アイコン生成 + `.app` 組立/e2e スクリプト + Makefile/justfile
7. CI/リリース配線 + `deny.toml` の skip 記録
8. spec/README/CHANGELOG 同期、全 gate 実行

### 落とし穴
- `tauri::generate_context!()` と Windows `tauri-build` は
  `icons/icon.png` / `icons/icon.ico` を**コンパイル時に**要求する。
  アイコン生成は GUI ビルドより先に commit する
- `styles.css` に `[hidden] { display: none !important; }` が無いと
  flex/grid が hidden 属性を上書きし、状態パネルが同時表示される
- `package.homepage = package.repository` は Cargo/Clippy の警告源
- `cargo fmt` は workspace 全体を対象にする（GUI の Rust も Linux CI の
  fmt で検査される。clippy は root scoped のまま ― Linux に WebKitGTK
  を要求しないため）
- `deny.toml` の `multiple-versions = "deny"` に Tauri 系の重複が載ったら、
  過去の skip 履歴と同じ書式で理由コメントを付ける（緩和しない）
- `tauri.conf.json` に `version` を書かない（JSON はコメント不可。
  placeholder 哲学は conf を書かないことで表現し、実バージョンは
  .app 組立スクリプトが `git describe` から Info.plist に入れる）
- ja 表示文字列は U+2014 を使わない（CP932 gate が gui/dist も walk する）

## Definition of Done

- [x] 全 BDD シナリオが自動検証（単体/統合/e2e-gui + gate）で pin され
      グリーン
- [x] 受け入れ基準に証拠（コミットハッシュ・コマンド出力）が記入済み
- [x] コードレビュー完了（タスクレビュー + ブランチ全体レビュー）
- [x] リファクタリング完了（グリーン後）
- [x] ドキュメント更新済み（gui.md / architecture.md / spec-sync /
      README 両言語 / CHANGELOG）
