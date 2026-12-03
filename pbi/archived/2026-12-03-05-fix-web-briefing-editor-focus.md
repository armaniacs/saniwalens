# PBI: ブリーフィング編集 textarea のフォーカス/キャレット保持と
# 空白ドラフト時の二重確認の緩和

## ユーザーストーリー

web 最適化画面でブリーフィングを編集するユーザーとして、
編集中に裏で briefing の再取得（settle）や target 変更による再描画が
起きても、textarea のフォーカスとキャレット位置が保持されていてほしい。
なぜなら、入力テキストは保持される（契約ピン済み）のにキャレットが
末尾へ飛ぶため、長文編集で毎回位置を探し直すことになるから。
あわせて、空白のみのドラフトで「骨格警告の確認 → サーバ 400
`briefing_empty`」という二重確認の袋小路を緩和したい。

## 優先度

- 順位: 05 / 全候補数 4
- RICE スコア: 1.1（Reach=2 / Impact=1 / Confidence=80% / Effort=1.5）
- 根拠: 機能の使い勝手を左右する UX 瑕疵だが、テキストは失われず、
  影響は編集中の操作感に留まる。実装は再描画のタイミング制御を
  扱うため工数は他候補より重い
- 依存: なし（ただし 03 とは触るファイルが非重複のため並列可）

## 背景

- 発生源: PBI 2026-12-03-01（archived）のブランチ全体レビュー
  （Minor 1: renderBriefingEditor には directiveEditorRefocus に相当する
  復元がない。Minor 3: 空白のみのドラフトが confirm → 400 の二段構えに
  なる。どちらも note-only として積まれた）
- 不変の設計: 「UI は事前検査をしない。判定はサーバが唯一持つ」
  （optimize.js の startPlan コメント）。本 PBI はこの設計を崩さない
- テキスト保持の契約: tests/web_asset_contracts.rs が
  onOptimizeBriefingInput の no-repaint と state ミラーを pin 済み。
  本 PBI はその上にフォーカス/キャレットの復元を載せる

## BDD受け入れシナリオ

```gherkin
Scenario: 編集中の再描画でキャレットが飛ばない
  Given ユーザーがブリーフィング編集モードで textarea の中ほどに
    キャレットを置いている
  When 裏で briefing の再取得が完了し、再描画が走る
  Then textarea のテキスト、フォーカス、キャレット位置が保持される
    （既存の directives エディタの directiveEditorRefocus と同型の解）

Scenario: 空白のみのドラフトの確認文言が結果を予告する
  Given ユーザーが本文をすべて削り、空白のみのドラフトを適用している
  When プラン生成を開始する
  Then 骨格警告の確認文言は「本文が空になる」旨を含み、
    承諾した場合はサーバの 400 briefing_empty が
    既存の plan エラー領域に表示される（クライアント側での拒否はしない）

Scenario: テキスト保持の既存契約は壊れない
  Given 既存の契約テスト（no-repaint、state ミラー）が pin している
  When 本変更を加える
  Then 既存の契約テストは無変更でグリーンであり、
    新しい pin がフォーカス復元の呼び出しを追加で保証する
```

## 受け入れ基準

- [x] 編集 textarea が、settle 再描画・target 変更再描画の後も
      フォーカスとキャレット位置を保持する
  証拠: 24748ec。settle は finally 内 capture→rerender→restore、
  target 変更も同型。e2e は実応答（500ms 遅延）下で
  focus/selectionStart/End/テキストを pin
- [x] directives エディタと同型の復元機構であり、新規の機構を
      作らない（重複実装の禁止）
  証拠: briefingEditorCaret/restoreBriefingEditorCaret が
  directiveEditorRefocus と同居・同型、refocus 優先とは else で合成
  （契約 pin が順序を pin）
- [x] 空白のみのドラフトの confirm 文言に「本文が空になる」旨が
      入る（EN/JA。i18n 追加は両言語対称、ja は CP932 内）
  証拠: 578d662、briefing_skeleton_empty_body を EN/JA 対称で追加、
  iconv CP932 検証済み（レビュー確認）
- [x] クライアント側の事前検査（空判定の送信止め）を持ち込まない
  証拠: 空フラグは文言選択のみに使用。e2e が空白ドラフトを
  そのまま送信し 400 `briefing_empty` がバナーに出ることを pin
- [x] 契約テスト（web_asset_contracts.rs）にフォーカス復元の pin が
      追加され、既存 pin は無変更でグリーン
  証拠: 差分は純追加、既存 pin のアンカー変更なし（レビュー確認）

## テスト戦略

- 単体（web_asset_contracts.rs）: フォーカス復元の呼び出しが
  再描画経路に存在することの pin（既存の
  directive_typing_does_not_rebuild_the_dashboard 型）
- E2E（15 spec に追加）: 編集中に再描画が起きる状況を作り、
  フォーカス/キャレットが保持されること。再描画の誘発は既存 spec の
  待ち合わせ手法に倣う
- 空白ドラフトの確認文言は e2e で文言 assert（400 表示は既存の
  plan エラー経路の再利用なので新規 pin は文言のみでよい）

## 実装者向け注記

- directives エディタの directiveEditorRefocus（app.js）を先に読むこと。
  ミラー state から textarea を復元する既存解の同型にする
- キャレット位置の保存・復元は selectionStart/selectionEnd。
  再描画の直前に保存し、復元後に setSelectionRange する
- 再描画が編集中に走るのは「ブリーフィング取得の settle」「target 変更」
  の 2 経路。どちらでも復元が効くことを e2e で確認する
- i18n 文言追加時は dead-key gate と（03 完了後なら）CP932 gate が
  実行中に効く
- 03 と並列で着手できる（触るファイルが非重複）が、
  e2e/15 spec を両方が触る可能性が出たら直列化すること

## 見積もり

3（再描画タイミングの制御 + e2e の誘発工作を含む）

## Definition of Done

- [x] 全 BDD シナリオが自動テストとして実装されパスする
  証拠: シナリオ 1 は e2e（実応答下の保持）、2 は文言 assert + 400 経路、
  3 は契約 pin。15 spec 8/8
- [x] 既存の契約テストが無変更でグリーン（弱化なし）
  証拠: レビューが差分の純追加を確認
- [x] full cargo test / web-check / 15 spec がグリーン
      （assets 触りのため embedded-assets 規約どおり）
  証拠: コミットごとに cargo 1500 passed、web-check グリーン、
  15 spec 8/8、fmt/clippy クリーン
- [x] コードレビュー完了
  証拠: タスクレビュー Approved（Critical/Important なし）。
  Minor 1 の境界は spec に織り込み済み（49dd0f2）。
  ラウンド全体レビュー Ship-ready
- [x] CHANGELOG の [Unreleased] に利用者視点の 1 行追記
  証拠: [Unreleased] Fixed に追記（サーバ判定を維持する旨を含む）
