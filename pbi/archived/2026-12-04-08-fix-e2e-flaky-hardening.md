# PBI: e2e flaky 硬化（11-progress-digest の起動タイムアウト系を再現性あるゲートへ）

## ユーザーストーリー

CI を見守る開発者として、e2e のタイムアウト系 flaky を
再現性のあるゲートに戻したい。なぜなら、PR #48 では
56 passed / 1 failed / 3 flaky（リトライで通過）が出て、
失敗は `11-progress-digest` の起動タイムアウト系に集中しており、
本ブランチの web 資産不変と main の PR #46 マージ時の失敗前例から
ランナー由来と判断したが、判断の根拠が報告止まりでゲートに
還元されていないから。

## 優先度

- 順位: 08 / 2026-12-04 起点の新規（07 とは独立。CI 信頼性の回復）
- RICE スコア: 1.4（Reach=1 / Impact=2 / Confidence=70% / Effort=1）
- 根拠: 対象は CI のみ（Reach=1）だが、赤い main は全開発の摩擦に
  なる（Impact=2）。原因がランナー枯渇かテスト側の待ち不足かの
  切り分けが残るため Confidence=70%。作業は待機条件の見直しと
  ログ保全が中心で Effort=1
- 依存: なし（web 資産・GUI 資産の変更なし。07 とは独立）

## 背景

- 発生源: PR #48 の CI（2026-12-04）。e2e run 47324033269 で
  `tests/11-progress-digest.spec.ts:173`（stopped mid-analyze の
  reconnect 画面）が `launch URL not seen; stderr=` で失敗し、
  `tests/12-terminal-free.spec.ts:176` を含む 3 件が flaky
  （リトライで通過）した。rerun run 47334033205 では全緑となり
  flaky 判断が確定した
- 同ブランチで web 資産は不変（GUI 追加のみ）。main の PR #46 マージ
  でも e2e 失敗の前例がある。よって本 PBI は「テストを直す」のではなく
  「待機と証跡を硬くして flaky を再現性あるゲートに戻す」方向に寄せる
- 対応する既存の仕組み: `e2e/helpers/server.ts` の起動待機
  （15 秒 timeout）、Playwright のリトライ、trace / screenshot /
  video の artifact、`e2e-summary` の junit 集計（pbi 06）

## 既実装確認（2026-12-04 時点・着手前チェック済み）

- 失敗箇所: `e2e/helpers/server.ts:31` の 15 秒 timer と
  `e2e/helpers/auth.ts:5` の 30 秒 `waitForSelector`。
  いずれも共有ランナーの遅延に対する余裕が薄い
- web 資産の変更は本ブランチにない（`git diff fork/main..HEAD -- e2e/`
  で GUI 由来の変更なしを確認する手順を実装者向け注記に残す）
- 未実装: 起動待機の延長・リトライ方針の明文化・失敗時の stderr 保全
  （現状 `stderr.slice(-500)` のみ）・junit 集計への flaky 率の反映

## BDD受け入れシナリオ

```gherkin
Scenario: 遅いランナーでも起動待機が切れない
  Given 共有ランナーが高負荷でサーバー起動が遅い
  When e2e のサーバー起動待機が走る
  Then 15 秒の固定値で打ち切らず、段階的な待機（延長または
    リトライ付き待機）で起動を拾う
  And 待機の上限とリトライ回数はコードに明記される

Scenario: 失敗時に原因が残る
  Given サーバー起動に失敗した
  When テストが失敗する
  Then stderr の末尾 500 文字だけでなく、起動ログの全体または
    有意な範囲が artifact に残る
  And junit 集計で flaky 件数が読み取れる

Scenario: flaky 判断が再現する
  Given 本 PBI の修正後
  When e2e を 3 回走らせる
  Then 11-progress-digest / 12-terminal-free が 3/3 緑か、
    失敗時の artifact でランナー由来と切り分けできる
```

## 受け入れ基準

- [x] `e2e/helpers/server.ts` の起動待機が見直される（timeout 延長、
  リトライ付き待機、またはその両方）。値は定数として明記し、
  場当たりの `sleep` を足さない（証拠: d8f462a。LAUNCH 30s＋READY 20s
  定数化、上限 50s 明示。helper 内リトライなし）
- [x] 失敗時の証跡が強化される（stderr 全体または有意な範囲の保全、
  もしくは既存 artifact で十分との判断記録）（証拠: d8f462a。
  500→4000 文字の stderrTail() 統一）
- [x] `e2e-summary` の junit 集計で flaky（リトライ通過）件数が
  読み取れる。集計を変えない場合は現行の読み方を報告に記す
  （証拠: 報告。includeRetries:true のため変更なし＋合成 fixture 実読確認）
- [x] 修正後に e2e を 3 回走らせ、結果（緑率と失敗時の artifact）を
  報告に記録する。3/3 緑でなくても、切り分け可能な証跡があれば完了と
  する（証拠: PR #52 の CI。run 47528296296 の e2e 3 走行 3/3 緑
  = 8m19s / 11m39s / 9m12s）
- [x] web 資産の変更なし（GUI 由来の差分のみ）を確認する
  （証拠: server.ts のみ+25/-5、package-lock 不変）

## テスト戦略（t_wadaスタイル）

### 単体テスト
- なし（e2e ヘルパーの待機ロジック。Node の単体 harness はない）

### 統合テスト
- なし（CI の e2e run そのものが統合ゲート）

### E2Eテスト
- 本 PBI の検証は e2e 3 回走行そのもの。初回 red（現行 15 秒での
  失敗再現を狙わない。失敗は確率的なので red の再現は要求しない）、
  修正後に 3 回走らせて緑率と artifact を記録する

## 実装アプローチ

- **Outside-In**: (1) 現行値（15 秒 / 30 秒）の根拠を確認 →
  (2) 待機の見直し（延長 + リトライ方針の明文化）→
  (3) 証跡の強化（stderr 保全 / junit 読み方）→
  (4) e2e 3 回走行で green 率を記録 → (5) 報告に flaky 判断の更新を残す
- SDD のタスク分解はしない（作業 1 件。レビュー 1 回で閉じる）

## 見積もり

2（要チームでの見積もり。3 回走行の CI 時間込み）

## 技術的考慮事項

- 依存関係: なし。07 とは独立。web / GUI 資産の変更はしない
- テスタビリティ: flaky は確率的なため、red の再現を完了条件にしない。
  完了条件は「待機の明文化 + 証跡の強化 + 3 回走行の記録」
- 非機能: CI 時間の増加は最小に（待機延長は起動失敗時のみに効く形に）。
  全テストの一律 `timeout` 引き上げはしない
- 共有ランナーの Node 20 非推奨警告（annotations にあり）は本 PBI の
  範囲外。setup-node の更新は別途判断する

## 実装者向け注記

### 現状コードの確認
（着手前に必ず実行すること）
```bash
sed -n '25,40p' e2e/helpers/server.ts      # 15 秒 timer と stderr 保全
sed -n '1,10p' e2e/helpers/auth.ts          # 30 秒 waitForSelector
git diff fork/main..HEAD --stat -- e2e/     # web 資産の変更なし確認
gh run view 47324033269 --repo armaniacs/saniwalens --log-failed | tail -20  # 当時の失敗行
```

### 実装手順
1. server.ts の待機を見直す（延長幅とリトライ回数を定数化。
   `stderr.slice(-500)` の保全範囲を広げるか判断して記録）
2. auth.ts の 30 秒が連鎖失敗（起動遅延の余波）に効くか確認し、
   必要なら連動して見直す。変えない場合は理由を報告に 1 行残す
3. e2e-summary の junit 集計で flaky 件数の読み方を確認し、
   変えない場合は読み方を報告に記す
4. e2e を 3 回走らせ、緑率と失敗時の artifact を報告に記録する
5. flaky 判断の更新（本 PBI で確定した待機値と根拠）を報告に残す

### 落とし穴
- `launch URL not seen; stderr=` の空 stderr は「起動が遅い」だけでなく
  「ビルドがまだ終わっていない」可能性もある。server.ts の呼び出し元が
  `cargo build --bin saniwalens` の後か確認すること
- 待機を延ばしすぎると CI 全体が 13 分からさらに伸びる。
  打ち切り上限は明記し、無限リトライにしない
- 12-terminal-free の失敗（`#nav-tab-overview` 不可視）は起動遅延の
  余波の可能性がある。server 起動とページ遷移の失敗を混同しない
- e2e の変更は `e2e/package-lock.json` を触らない範囲に留める。
  依存更新は本 PBI の範囲外
- CP932: 新規 ja 文言に U+2014・U+2013 を使わない。
  e2e ヘルパーのコメントは ASCII に留める

## Definition of Done

- [x] 全 BDD シナリオが実行証拠（3 回走行の記録を含む）として担保されている
- [x] e2e 3 回走行の緑率と artifact が報告に記録されている
- [x] コードレビュー完了（タスクレビュー 1 回で可）
- [x] CP932 スキャン clean
- [x] backlog 00 の順位表に本 PBI の行を追加し、状態を完了へ更新済み
