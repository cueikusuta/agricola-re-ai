with open('docs/card-implementation-diff.md', 'r', encoding='utf-8') as f:
    content = f.read()

# Fix first conflict block (lines 21-35)
old_block1 = """<<<<<<< HEAD
|| `src/cards/*.rs` が定義するカードID | 284 |
|| 同・定義の総数（人数別バリアントを含む） | 290 ||
|| 一次台帳が「実装済み」と主張するID | 34 ||
|| 差分が1件以上あるカード | 257 ||
|| うち**重い差分**（下記3節） | 18 ||
|| 情報提供の差分だけのカード | 238 ||
=======
|| `src/cards/*.rs` が定義するカードID | 285 ||
|| 同・定義の総数（人数別バリアントを含む） | 291 ||
|| 一次台帳が「実装済み」と主張するID | 34 ||
|| 差分が1件以上あるカード | 258 ||
|| うち**重い差分**（下記3節） | 18 ||
|| 情報提供の差分だけのカード | 239 ||
>>>>>>> origin/main"""

new_block1 = """|| `src/cards/*.rs` が定義するカードID | 285 |
|| 同・定義の総数（人数別バリアントを含む） | 291 |
|| 一次台帳が「実装済み」と主張するID | 34 |
|| 差分が1件以上あるカード | 258 |
|| うち**重い差分**（下記3節） | 18 |
|| 情報提供の差分だけのカード | 239 |"""

content = content.replace(old_block1, new_block1)

# Fix second conflict block (lines 45-47)
old_block2 = """<<<<<<< HEAD
- コードにあるが一次台帳が未実装と主張するID: 251 件
- `build_default_registry()` に未接続のID: A036, D009

=======
- コードにあるが一次台帳が未実装と主張するID: 251 件
>>>>>>> origin/main"""

new_block2 = """- コードにあるが一次台帳が未実装と主張するID: 251 件
- `build_default_registry()` に未接続のID: A036, D009"""

content = content.replace(old_block2, new_block2)

# Fix third conflict block (lines 84-88)
old_block3 = """<<<<<<< HEAD
|| `preliminary-says-unimplemented` | 情報提供 | 250 |
=======
|| `preliminary-says-unimplemented` | 情報提供 | 251 |
>>>>>>> origin/main"""

new_block3 = """|| `preliminary-says-unimplemented` | 情報提供 | 251 |"""

content = content.replace(old_block3, new_block3)

with open('docs/card-implementation-diff.md', 'w', encoding='utf-8') as f:
    f.write(content)
print('Done')