# PBI: Tauri ネイティブ GUI Slice 3b（optimize ワークフロー ― プランプレビュー → 確認 → バックアップ付き適用）

## ユーザーストーリー

設定の手入れを GUI で完結させたい開発者として、Doctor / Waste の所見の
上から optimize プランを作り、プレビューして確認し、バックアップ付きで
適用したい。なぜなら、「読むのは GUI、適用は CLI かブラウザ」という
往復は所見 → 行動のループを断ち切るから。

## 優先度

- 順位: 05 / 2026-12-04 起点の新規（04 の dialog 導入の後を推奨）
- RICE スコア: 0.7（Reach=1 / Impact=3 / Confidence=65% / Effort=3）
- 根拠: 価値（ループを断つ）は 3 本の中で最大だが、spec が明示した
  未確定性 ―「optimize ワークフローは、その UX がブラウザからの
  翻訳に耐えるなら」― を Confidence=65% に織り込んだ。第 1 タスクの
  判定スパイクで Confidence を更新して再見積もりする
- 依存: Slice 1（着地済み）。PBI 04 の dialog プラグインを確認 UI に
  利用する（soft 依存。04 未着手なら inline 確認 UI で代替し、
  その判断を報告に記録）

## 背景

- 発生源: `docs/specs/gui.md` Roadmap Slice 3 の後半。ユーザーの
  「Doctor の結果は見えるけど、クリーンアップはできない？」
  （2026-12-04、実ウィンドウ目視中の指摘）が直接の契機
- 対応する既存機能は 2 つ: CLI の `saniwalens optimize`
  （アドバイザでプラン作成）+ `--apply`（プラン保存とハーネス自身の
  セッションでの適用、backups 自動保存）と `saniwalens cleanup`
  （plans / backups の一覧・掃除）。web には Optimize タブの
  plan → review → apply フローがある（applicable / proposal-only の
  区分は PBI 2026-12-02-02 が合同テスト済み）
- **安全の絶対条件**: 適用はユーザーの実設定を書き換える。バックアップ
  無しの適用経路を GUI 独自に作らない。プラン保存・バックアップは
  CLI `--apply` と同じ実体（`$XDG_STATE_HOME/saniwalens/plans/` と
  `backups/`）を共有する

## 既実装確認（2026-12-04 時点・着手前チェック済み）

- CLI: `Optimize`（scope / directive / frozen / print / apply /
  timeout 付き）と `Cleanup` のサブコマンド実装済み
  （src/cli/mod.rs:251-295, 524-553 と Cleanup 定義）。
  `--apply` は「プラン保存 + ハーネスの対話セッションを開いて適用」
- web: Optimize タブの plan → review → apply と briefing 編集が
  実装済み（docs/specs/web.md の該当契約）
- GUI: 変更系 IPC はゼロ（`get_*` / `run_analyze` / `reveal_store` の
  み。AnalyzeGuard は RAII 化済み）。tauri-plugin-dialog は未導入
  （PBI 04 の範囲）
- ストレージ: plans / backups の実体と `cleanup` の掃除経路は CLI 側に
  実装済み（GUI からは同じ実体を読む）

## BDD受け入れシナリオ

```gherkin
Scenario: 所見の上からプランを作り、プレビューしてから適用する
  Given analyze 済みのストアと適用可能な所見がある
  When Optimize を実行してプランを作る
  Then プランがプレビュー表示され、適用可能な変更と
    proposal-only の項目が区別される
  When 確認ダイアログで適用を承認する
  Then 適用が走り、バックアップの保存先が UI に示される

Scenario: 適用の取り止め
  Given プランのプレビューを開いている
  When 確認ダイアログでキャンセルする
  Then 設定は一切変更されず、作成済みプランは保持される

Scenario: 適用中の多重実行はできない
  Given 適用が進行中である
  When もう一度適用を試みる
  Then 「実行中」の通知が出て二重に走らない
  And 適用が panic で中断しても次の実行が阻害されない
    （AnalyzeGuard と同型の RAII ガード）

Scenario: 保存済みプランとバックアップは GUI からも整理できる
  Given CLI の --apply が作った plans / backups がある
  When GUI の cleanup 画面を開く
  Then 一覧とサイズが表示され、明示的な操作でのみ削除できる
```

## 受け入れ基準

- [x] **第 1 タスク（判定スパイク）**: web Optimize フローのネイティブ
  再現案（プラン取得 → プレビュー → applicable / proposal-only の
  区別 → 確認 → 適用 → 進捗 → バックアップ表示）を 1 枚に書き、
  「翻訳に耐える / 耐えない」を裁定して報告に記録する。
  **耐えないと裁定した場合、本 PBI は BLOCKED として記録し、
  GUI から web Optimize への導線（説明 + 開くボタン等）を
  代替案として小さく実装して完了とする**（証拠: スパイク報告。裁定 GO、再見積 8→5。代替不要）
- [x] 変更系 IPC（プラン作成 / 適用 / cleanup）は blocking 分離 +
  進捗イベント + 多重実行ガード（RAII）で実装する
  （証拠: Task A/B の pin テスト。報告参照）
- [x] プラン保存とバックアップは CLI `--apply` と同じ実体を共有し、
  GUI と CLI が同じ plans / backups を読めることを pin するテストが
  ある（証拠: Task A/B の pin テスト。報告参照）
- [x] 適用の確認ダイアログは対象ファイルとバックアップ先を明示し、
  キャンセルで何も変わらない（証拠: インライン role=dialog＋Aborted 経路 pin＋合成環境の手動確認）
- [x] 実設定を書き換える自動テストは存在しない。適用のテストは合成
  `CLAUDE_CONFIG_DIR` / 合成 fixture のみを対象にする
  （証拠: 合成 fixture のみ。実設定書換えテストなし）
- [x] en/ja 辞書のキー対称 + CP932 ファミリ下限の更新
  （証拠: web-check 計数。下限 144→178→195）
- [x] `cargo test --workspace` / `e2e-gui.sh` / `node --check` /
  `bash -n` / `cargo deny check` 全て緑
  （証拠: 1554 passed・e2e-gui 8/8・web-check 緑・deny 変更なし緑）
- [x] spec gui.md（Slice 3 の記述と本ワークフロー契約）を現実へ同期。
  web.md 側に影響が出ないことを確認（証拠: 266bea6。web.md 不変）

## テスト戦略（t_wadaスタイル）

### 単体テスト
- プラン DTO の変換、applicable / proposal-only 区分の写像、
  guard の二重排除、バックアップパス解決、cleanup の削除対象選択
  （いずれも失敗経路を `.expect` で pin）
- 確認ダイアログの承認 / キャンセル分岐は、ダイアログ結果を入力とする
  純関数に切り出して落とす

### 統合テスト
- GUI と CLI の plans / backups 共有: 同じ実体への書き込みと読み出しを
  合成環境で往復させる
- `e2e-gui.sh`（plugin 載せ込みと .app 組立の継続担保）

### E2Eテスト
- 実設定への適用は自動化しない（privacy・安全規約）。合成
  `CLAUDE_CONFIG_DIR` の fixture 環境でのみ行う（CLI のテストが
  その流儀）。実環境での最終確認は 1 回の手動実行を報告に記す

## 実装アプローチ

- **Outside-In**: (1) スパイク: web フローを読み、ネイティブ再現案の
  1 枚を書いて裁定 → (2) red: プラン DTO / guard / バックアップ解決の
  単体テスト → (3) 変更系 IPC（CLI の optimize --apply 経路を
  ライブラリ越しに呼ぶ。アドバイザ起動とバックアップの実装を
  GUI 側で複製しない）→ (4) gui/dist のプレビュー・確認・進捗・
  cleanup 画面 → (5) CP932 下限更新 → (6) docs 同期
- SDD のタスク分解の目安: Task 0（スパイク + 裁定）、Task A
  （IPC + 単体）、Task B（フロントエンド）、Task C（cleanup 画面 +
  docs）。Task 0 の裁定で BLOCKED の場合は 04 と同型の小さな
  代替実装に縮約する

## 見積もり

8（スパイクの裁定後に再見積もり。BLOCKED の場合は代替実装 1-2）

## 技術的考慮事項

- 依存関係: Slice 1 + PBI 04（soft）。CLI の optimize / cleanup 実装と
  web の Optimize フローが SSOT
- テスタビリティ: 適用経路はライブラリ越しに CLI と同一経路を通す
  ことで、GUI 独自の危険分岐を構造的に作らない
- 非機能: アドバイザ実行は長時間になりうる（CLI に timeout オプション
  がある）。Analyze とは別の長時間進捗表示と、多重実行ガードの
  別スロッド（Analyze と適用は互いに塞がない）が必要
- セキュリティ: プラン適用は「ユーザーが確認した後にだけ、CLI と同じ
  経路で」実行する。進捗イベントに機微なファイル内容を載せない

## 実装者向け注記

### 現状コードの確認
（着手前に必ず実行すること）
```bash
sed -n '524,560p' src/cli/mod.rs            # Optimize / --apply の実行経路
grep -n "Cleanup" src/cli/mod.rs | head -3  # plans / backups の掃除
grep -rn "optimize" src/web/api.rs | head   # web 側の契約面
grep -rn "backups" src/ | head              # バックアップ実体
```

### 実装手順
1. スパイク（裁定 1 枚 + 報告）。耐えないなら代替の web 導線へ縮約
2. 単体テスト（red）: DTO / guard / バックアップ解決
3. 変更系 IPC（green）: CLI の同一経路を呼ぶ。進捗イベントは
   `saniwalens://progress` の stage 語彙を拡張するか、optimize 用の
   新イベントにするかは実装で決めて報告に記録
4. gui/dist: プランプレビュー（applicable / proposal-only の区別）+
   確認ダイアログ + 適用進捗 + 結果（バックアップ先表示）+
   cleanup 画面
5. CP932 下限更新、実起動 1 回（合成環境でプレビューまで）を報告に記す
6. spec gui.md / web.md（影響有無の確認）の同期

### 落とし穴
- web の Optimize はセッショントークン等の web 固有の状態を持つ
  （session storage 契約）。GUI に不要な部分を持ち込まない
- アドバイザの起動は harness ごとに作法が違う（headless 実行・
  raw ログ出力等。CLI 実装と cli.md 参照）。GUI から起動するときの
  作業ディレクトリと環境変数の受け渡しを CLI と揃える
- 適用中に Analyze を走らせるとストアが入れ替わる。guard を
  別スロットにするか、排他にするかを決めて pin する（既定案: 別スロッド）
- 「キャンセルで何も変わらない」にはプランの破棄も含まれない
  （プランは保持。消すのは cleanup の明示操作だけ）― UI 文言と
  実装の両方で一貫させる
- 進捗イベントへの機微情報（ファイルの中身、トークン等）の混入
- CP932: プラン本文はアドバイザ由来で CP932 外文字を含みうる
  （gate は GUI の ja リテラルを walk するだけで、データは対象外。
  表示は textContent 経由なので壊れないが、gate の対象を
  拡張しないこと）

## Definition of Done

- [x] スパイクの裁定が記録され、本実装または BLOCKED + 代替の
      どちらかで完了している
- [x] 全 BDD シナリオが自動テスト（合成環境）または実行証拠として
      担保されている
- [x] `cargo test --workspace` / `e2e-gui.sh` / `web-check` /
      `cargo deny check` が全て緑
- [x] コードレビュー完了（SDD のタスクレビュー + ブランチ全体レビュー）
- [x] グリーン後のリファクタリング完了
- [x] README（両言語）と spec gui.md の同期済み
