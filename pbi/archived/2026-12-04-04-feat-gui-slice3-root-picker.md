# PBI: Tauri ネイティブ GUI Slice 3a（ネイティブダイアログ + ドラッグ&ドロップで transcript root を指定）

## ユーザーストーリー

複数マシンやカスタム配置の transcript を持つ開発者として、
ネイティブのフォルダ選択（またはドラッグ&ドロップ）で transcript root
を指定して解析したい。なぜなら、CLI の `--projects` を使うためだけに
ターミナルを開くのは、GUI を第一表面にする流れに逆らうから。

## 優先度

- 順位: 04 / 2026-12-04 起点の新規（Slice 2 の 03 に続く。05 の
  確認ダイアログの土台を先に着地させる意図）
- RICE スコア: 1.1（Reach=1 / Impact=2 / Confidence=80% / Effort=1.5）
- 根拠: 価値は明確だが対象ユーザーは標準配置でない人に限定される
  （Reach=1）。一方で `tauri-plugin-dialog` の導入と capability 設計は
  PBI 05（optimize 適用の確認ダイアログ）の前提になるため、難所を
  先に小さく抜く配置
- 依存: Slice 1（着地済み）。PBI 03 とは独立。PBI 05 は本 PBI の
  dialog 導入を soft に利用する（先行推奨）

## 背景

- 発生源: `docs/specs/gui.md` Roadmap Slice 3 の前半
  （native file dialogs + drag-and-drop for custom harness root
  override、`tauri-plugin-dialog`）。Slice 1 では dialog プラグインを
  依存に含めない判断を明示的に取っている（依存グラフと deny 対象を
  Slice 1 で増やさないため）
- 対応する既存機能は CLI の `--projects`（`Command::Analyze` /
  `Command::Optimize` の transcript root 上書き）。web には root
  上書きの経路が無い（grep 済み）― GUI は CLI の語彙に合わせる
- 「root を変えたら何が起きるか」の意味論は CLI に従う
  （同一ストア経路・`config_db_for_harness` ゲート・既存 analyze 経路）。
  GUI 独自のストア分岐を作らない

## 既実装確認（2026-12-04 時点・着手前チェック済み）

- CLI: `--projects` は `Analyze` / `Optimize` に存在
  （src/cli/mod.rs:81-85, 251-255）。検証・エラー文言の実装がそこにある
- GUI: `run_analyze` は harness のみ受け取り、root 上書きは無い。
  `gui/src-tauri` の capabilities は `core:default` のみで、
  `tauri-plugin-dialog` は依存に無い（grep 済み）
- drag-and-drop: gui/dist にも gui/src-tauri にも実装なし
- テスト: root 上書きの単体テストは CLI 側にのみ存在

## BDD受け入れシナリオ

```gherkin
Scenario: フォルダ選択で transcript root を上書きして解析する
  Given GUI が起動している
  When ユーザーが root 選択を開き、ネイティブダイアログで
    transcript の projects ディレクトリを選ぶ
  Then 選択パスがレールに表示され、Analyze がその root に対して走る
  And 進捗イベントと完了後の再読込は既存の挙動と同じである

Scenario: ドラッグ&ドロップでも同じ効く
  Given ファイルマネージャからフォルダをドラッグしている
  When GUI ウィンドウへドロップする
  Then そのパスが transcript root として設定され、再 Analyze を
    促す表示が出る

Scenario: キャンセルしても状態は変わらない
  Given root 選択のネイティブダイアログが開いている
  When ユーザーがキャンセルする
  Then root は既定のまま、UI の状態も変わらない

Scenario: 不適なパスは丁寧に拒否される
  Given ユーザーがドロップまたは選択を行った
  When 指定が存在しない、またはディレクトリでない
  Then 既存の root のまま、理由が分かる言語で通知される
```

## 受け入れ基準

- [x] `tauri-plugin-dialog` が gui クレートに追加され、capability は
  必要最小限である。`cargo deny check` が新グラフで通る（重複が出た
  場合は理由コメント付き skip。policy は緩和しない）
  （証拠: fc0591a。deny 全 ok・skip なし・policy 無変更）
- [x] `run_analyze` が transcript root 上書き（省略可）を受け、CLI
  `--projects` と同じ検証経路（存在・ディレクトリ判定）を通る。
  単体テストが失敗経路（不存在 / ファイルを指す / 空文字）を
  `.expect` で pin する（証拠: analyze_inputs_* 3件＋kilocode 等価維持）
- [x] gui/dist に root 選択 UI（フォルダ選択ボタン、ドロップ領域、
  現在の root 表示、既定へ戻す）があり、root 変更後は再 Analyze を
  促す（証拠: c2115c5。smoke 64件の結線＋実行ピン）
- [x] drop されたパスの検証（ディレクトリ以外は拒否して通知）があり、
  キャンセルで状態が変わらない（証拠: c2115c5。Analyze 時検証＋
  直前 root へ revert の設計。drop 時 stat は IPC 追加が要るため見送り、
  コミットに記録。キャンセル不変は dialog null 経路）
- [x] en/ja 辞書のキー対称 + CP932 ファミリ下限の更新
  （証拠: web-check の gui-parity＋cp932-gui 緑、下限144）
- [x] `cargo test --workspace` / `e2e-gui.sh` / `node --check` /
  `bash -n` 全て緑。実ダイアログの起動確認を 1 回行い、報告に
  1 行で記す（スクリーンショット等は残さない）
  （証拠: c2115c5 時点で全緑。実起動は 0.6.10-39-gdb3b58f で
  Choose folder→キャンセル→Default 不変をユーザー確認済み）
- [x] spec gui.md（Roadmap と Backend Contract の当該節）と README
  両言語を現実へ同期（証拠: c2115c5）

## テスト戦略（t_wadaスタイル）

### 単体テスト
- root パラメータの DTO 変換と検証（不存在 / ファイル / 空文字 /
  正常系）。失敗経路は `.expect` で文言を固定
- run_analyze の引数拡張による既存 16+ テストの退行がないこと

### 統合テスト
- `e2e-gui.sh`（plugin が .app に載ることの実走担保）
- capability / manifest はビルドが通ることが第一の検査
  （dialog の権限不足は実行時にしか出ないため、実起動 1 回を証拠に取る）

### E2Eテスト
- ネイティブダイアログそのものは自動化しない（OS 権限・privacy 規約）。
  手動確認 1 回を報告に記す
- ドロップの DOM 側挙動はヘッドレススモークで疑似 drop イベントを
  流して検証する（PBI 03 で commit したスモーク driver を拡張）

## 実装アプローチ

- **Outside-In**: (1) red: run_analyze の root 引数テスト（不存在 /
  正常系）→ (2) IPC 引数拡張と検証経路（CLI の `--projects` 検証を
  同一経路で呼ぶ。ロジックの複製をしない）→ (3) dialog プラグイン導入
  （Cargo.toml / lib.rs の plugin 登録 / capabilities）→ (4) gui/dist
  の UI と drag-drop → (5) CP932 下限更新 → (6) docs 同期
- SDD のタスク分解の目安: Task A（plugin + IPC + 単体）、
  Task B（フロントエンド + drop + CP932 + docs）

## 見積もり

3（要チームでの見積もり）

## 技術的考慮事項

- 依存関係: Slice 1。PBI 05 は本 PBI の dialog 導入を利用する
  （soft 依存。05 単独で進める場合は inline 確認 UI で代替し、
  その判断を 05 の報告に記録する）
- テスタビリティ: 検証ロジックは純関数化して単体で落とす。
  ネイティブ側はビルド + 実起動 1 回で担保
- 非機能: capability は最小権限（`dialog:allow-open` 等の必要分のみ）。
  deny ポリシーは緩和しない
- macOS の未署名 .app での dialog 動作は entitlements 追加不要の
  想定だが、実起動で確認する

## 実装者向け注記

### 現状コードの確認
（着手前に必ず実行すること）
```bash
sed -n '81,90p' src/cli/mod.rs            # --projects の CLI 側定義と doc
grep -rn "projects" src/adapter/harness.rs | head   # root 解決の既存経路
cat gui/src-tauri/capabilities/default.json
grep -rn "dialog" gui/src-tauri/           # 0 件であること（Slice 1 決定）
```

### 実装手順
1. run_analyze の root 引数テスト（red）→ IPC 拡張 + CLI と同じ検証
   経路の呼び出し（green）。root は「Analyze 時の一次指定」とし、
   UI で明示的に消すまで残る形にする（勝手に既定へ戻さない）
2. `tauri-plugin-dialog` の導入（gui/src-tauri/Cargo.toml、lib.rs の
   `.plugin(tauri_plugin_dialog::init())`、capabilities に必要権限）。
   `cargo deny check` を回し、指摘は理由コメント付き skip で記録
3. gui/dist: 選択ボタン（`window.__TAURI__.dialog` 経由の open）、
   ドロップ領域、現在 root の表示、既定へ戻す、再 Analyze 促し
4. drop 検証（ディレクトリ判定）と通知（en/ja）
5. CP932 下限更新（fixture 経路は既存のまま）
6. 実起動 1 回（ダイアログを開いてキャンセルまで）を報告に記す
7. spec gui.md / README 両言語の同期

### 落とし穴
- Tauri v2 の drop は webview 側の `dragDropEnabled` 設定と
  `tauri://drag-drop` イベントで扱う。生 DOM の drop ハンドラと
  競合させない（設定を 1 つに寄せる）
- dialog の戻りは配列（複数選択設定による）。単一選択に限定しても
  配列で返る前提で受ける
- root を変えて Analyze するとストアの内容が差し替わる。MetaPayload の
  analyzed_at / 件数の再読込を忘れない（Analyze 完了経路と同じ）
- capability の権限名を緩めに取りすぎない（`core:default` + dialog の
  必要アクションのみ）。ディレクトリ読み取り系の汎用権限は足さない
- plugin 追加で Cargo.lock の重複バージョンが出ることがある。
  Task 1 は「重複なし」だったが、plugin で変わる可能性はある
  （deny が指摘したら理由 + 由来 + 日付のコメント付き skip）

## Definition of Done

- [x] 全 BDD シナリオが自動テストまたは実行証拠（実起動 1 回の記録を
      含む）として担保されている
- [x] `cargo test --workspace` / `e2e-gui.sh` / `web-check` /
      `cargo deny check` が全て緑
- [x] コードレビュー完了（SDD のタスクレビュー + ブランチ全体レビュー）
- [x] グリーン後のリファクタリング完了
- [x] README（両言語）と spec gui.md の同期済み
