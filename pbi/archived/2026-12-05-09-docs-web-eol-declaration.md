# PBI: web UI の EOL 宣言と凍結規則（削除ラウンド Phase 0）

## ユーザーストーリー

saniwalens を保守する開発者として、web UI の廃止予定と凍結規則を文書に
固定したい。なぜなら、宣言なき strangler は「直していいのか」の判断を
毎回発生させ、実装の注力を CUI と GUI に寄せるという目的が曖昧になるから。

## 優先度

- 順位: 09 / 2026-12-05 起点の新規（web 廃止ラウンドの先頭）
- RICE スコア: 2.0（Reach=1 / Impact=1 / Confidence=100% / Effort=0.5）
- 根拠: 効果は宣言そのもの（Reach=1、Impact=1）だが、確実性は 100% で
  Effort は最小。以降の全 PBI の前提になるため先頭に置く
- 依存: なし

## 背景

- 発生源: ユーザー指示「既存 web UI を削除する。GUI のほうが優位点が多い」
  （2026-12-05）＋ brainstorming 承認＋設計書
  `docs/specs/2026-12-05-web-removal-design.md`
- 設計: EOL 宣言を先行し、その日から web は機能追加停止（致命的不具合のみ
  修正可）。以降の CLI 充足・GUI 移植・終末一掃の全 PBI がこの宣言を前提にする

## 既実装確認（2026-12-05 時点・着手前チェック済み）

- `docs/specs/web.md` に EOL 記載なし（grep 済み）
- `README.md` / `README.ja.md` の web 言及に廃止帯なし
- `CHANGELOG.md` の Unreleased に宣言行なし

## BDD受け入れシナリオ

```gherkin
Scenario: web の廃止予定が文書で分かる
  Given リポジトリを読む開発者がいる
  When README（両言語）・web.md・CHANGELOG を見る
  Then web は廃止予定で機能追加停止中であることが分かる
  And 凍結規則（致命的不具合のみ修正可）が web.md に明記されている
```

## 受け入れ基準

- [x] `README.md` / `README.ja.md` に廃止帯がある（ja は CP932 内）
  - 証拠: `README.md:122`（End-of-life 帯）、`README.ja.md:125`
    （廃止予定帯。U+2014/U+2013 なしを確認）。いずれも 9496d72 で着地済み
- [x] `docs/specs/web.md` 冒頭に EOL 帯＋凍結規則がある
  - 証拠: `docs/specs/web.md:3-6`（frozen: no new features, critical
    fixes only＋設計書への参照）。9496d72 で着地済み
- [x] `CHANGELOG.md` の Unreleased に宣言行がある
  - 証拠: `CHANGELOG.md:13-16`（Deprecated 節）。9496d72 で着地済み

## テスト戦略（t_wadaスタイル）

### E2Eテスト
- なし（docs のみ）

### 統合テスト
- なし

### 単体テスト
- なし。代わりに `grep` で 4 ファイルのヒットを pin する（実装手順参照）

## 実装アプローチ

- docs 4 ファイルの追記のみ。`src/`・`gui/`・`e2e/` に触れない

## 見積もり

0.5（docs のみ）

## 技術的考慮事項

- ja 文言に U+2014（―）・U+2013 を使わない（CP932 規約）
- 凍結規則の文言は設計書セクション 1 と一字一句合わせる

## 実装者向け注記

### 現状コードの確認（着手前に必ず実行すること）

```bash
grep -n -i "web" README.md | head -n 10        # 帯の挿入位置の特定
grep -n -i "web" README.ja.md | head -n 10     # 同上
head -n 20 docs/specs/web.md                   # 冒頭の書式確認
head -n 30 CHANGELOG.md                        # Unreleased 節の書式確認
```

### 実装手順

1. README.md に廃止帯を追記
2. README.ja.md に同内容を日本語で追記（CP932 内）
3. web.md 冒頭に EOL 帯＋凍結規則を追記
4. CHANGELOG の Unreleased に宣言行を追記
5. 下記 grep で 4 ファイルのヒットを確認してコミット

```bash
grep -n -i "deprecated\|廃止予定\|end-of-life\|EOL" README.md README.ja.md docs/specs/web.md CHANGELOG.md
```

### 落とし穴

- `README.ja.md` のダッシュは U+2015（—）か ASCII ハイフンに寄せる
- CHANGELOG の Unreleased 節が無い場合は作らず、既存書式に従う

## Definition of Done

- [x] BDD シナリオが grep のヒットで担保されている
  - 証拠: `grep -n -i "deprecated\|廃止予定\|end-of-life\|EOL" README.md
    README.ja.md docs/specs/web.md CHANGELOG.md` が 4 ファイル全てに
    ヒット（README.md:122、README.ja.md:125、web.md:3、CHANGELOG.md:13-16）
- [x] CP932 規約内（新規 ja に範囲外文字なし）
  - 証拠: README.ja.md:125 に U+2014/U+2013 なし（走査済み）
- [ ] コードレビュー完了（docs のため軽微レビュー 1 回で可）
- [x] 4 ファイルの同期済み
