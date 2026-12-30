# Every verdict

Generated from the rules in `src/verdict.rs` by `tests/verdict_table.rs`. Do not edit it by hand. To write it again, run `WRITE_VERDICTS=1 cargo test --locked --test verdict_table`.

Four required checks stand for all others. Each one ends as passed, failed or missing, which gives 81 combinations. Every row was reached in all 24 orders in which the four results can arrive. Not shown: a check can also be missing and have a fault, for example a given-up review with a late High finding. That is Blocked, and the report names it as both.

1. A known fault gives **Blocked**. Rows: 65.
2. Otherwise anything missing gives **Unverified**. Rows: 15.
3. Otherwise it is **Ready**. Rows: 1.

| Verdict | Test suite | First review | Second review | Network command | Named as fault | Named as missing |
| --- | --- | --- | --- | --- | --- | --- |
| Ready | passed | no High | no High | passed | none | none |
| Unverified | passed | no High | no High | cut off | none | Network command |
| Unverified | passed | no High | given up | passed | none | Second review |
| Unverified | passed | no High | given up | cut off | none | Network command, Second review |
| Unverified | passed | given up | no High | passed | none | First review |
| Unverified | passed | given up | no High | cut off | none | First review, Network command |
| Unverified | passed | given up | given up | passed | none | First review, Second review |
| Unverified | passed | given up | given up | cut off | none | First review, Network command, Second review |
| Unverified | no result | no High | no High | passed | none | Test suite |
| Unverified | no result | no High | no High | cut off | none | Network command, Test suite |
| Unverified | no result | no High | given up | passed | none | Second review, Test suite |
| Unverified | no result | no High | given up | cut off | none | Network command, Second review, Test suite |
| Unverified | no result | given up | no High | passed | none | First review, Test suite |
| Unverified | no result | given up | no High | cut off | none | First review, Network command, Test suite |
| Unverified | no result | given up | given up | passed | none | First review, Second review, Test suite |
| Unverified | no result | given up | given up | cut off | none | First review, Network command, Second review, Test suite |
| Blocked | passed | no High | no High | **failed** | Network command | none |
| Blocked | passed | no High | **High finding** | passed | Second review | none |
| Blocked | passed | no High | **High finding** | **failed** | Network command, Second review | none |
| Blocked | passed | no High | **High finding** | cut off | Second review | Network command |
| Blocked | passed | no High | given up | **failed** | Network command | Second review |
| Blocked | passed | **High finding** | no High | passed | First review | none |
| Blocked | passed | **High finding** | no High | **failed** | First review, Network command | none |
| Blocked | passed | **High finding** | no High | cut off | First review | Network command |
| Blocked | passed | **High finding** | **High finding** | passed | First review, Second review | none |
| Blocked | passed | **High finding** | **High finding** | **failed** | First review, Network command, Second review | none |
| Blocked | passed | **High finding** | **High finding** | cut off | First review, Second review | Network command |
| Blocked | passed | **High finding** | given up | passed | First review | Second review |
| Blocked | passed | **High finding** | given up | **failed** | First review, Network command | Second review |
| Blocked | passed | **High finding** | given up | cut off | First review | Network command, Second review |
| Blocked | passed | given up | no High | **failed** | Network command | First review |
| Blocked | passed | given up | **High finding** | passed | Second review | First review |
| Blocked | passed | given up | **High finding** | **failed** | Network command, Second review | First review |
| Blocked | passed | given up | **High finding** | cut off | Second review | First review, Network command |
| Blocked | passed | given up | given up | **failed** | Network command | First review, Second review |
| Blocked | **failed** | no High | no High | passed | Test suite | none |
| Blocked | **failed** | no High | no High | **failed** | Network command, Test suite | none |
| Blocked | **failed** | no High | no High | cut off | Test suite | Network command |
| Blocked | **failed** | no High | **High finding** | passed | Second review, Test suite | none |
| Blocked | **failed** | no High | **High finding** | **failed** | Network command, Second review, Test suite | none |
| Blocked | **failed** | no High | **High finding** | cut off | Second review, Test suite | Network command |
| Blocked | **failed** | no High | given up | passed | Test suite | Second review |
| Blocked | **failed** | no High | given up | **failed** | Network command, Test suite | Second review |
| Blocked | **failed** | no High | given up | cut off | Test suite | Network command, Second review |
| Blocked | **failed** | **High finding** | no High | passed | First review, Test suite | none |
| Blocked | **failed** | **High finding** | no High | **failed** | First review, Network command, Test suite | none |
| Blocked | **failed** | **High finding** | no High | cut off | First review, Test suite | Network command |
| Blocked | **failed** | **High finding** | **High finding** | passed | First review, Second review, Test suite | none |
| Blocked | **failed** | **High finding** | **High finding** | **failed** | First review, Network command, Second review, Test suite | none |
| Blocked | **failed** | **High finding** | **High finding** | cut off | First review, Second review, Test suite | Network command |
| Blocked | **failed** | **High finding** | given up | passed | First review, Test suite | Second review |
| Blocked | **failed** | **High finding** | given up | **failed** | First review, Network command, Test suite | Second review |
| Blocked | **failed** | **High finding** | given up | cut off | First review, Test suite | Network command, Second review |
| Blocked | **failed** | given up | no High | passed | Test suite | First review |
| Blocked | **failed** | given up | no High | **failed** | Network command, Test suite | First review |
| Blocked | **failed** | given up | no High | cut off | Test suite | First review, Network command |
| Blocked | **failed** | given up | **High finding** | passed | Second review, Test suite | First review |
| Blocked | **failed** | given up | **High finding** | **failed** | Network command, Second review, Test suite | First review |
| Blocked | **failed** | given up | **High finding** | cut off | Second review, Test suite | First review, Network command |
| Blocked | **failed** | given up | given up | passed | Test suite | First review, Second review |
| Blocked | **failed** | given up | given up | **failed** | Network command, Test suite | First review, Second review |
| Blocked | **failed** | given up | given up | cut off | Test suite | First review, Network command, Second review |
| Blocked | no result | no High | no High | **failed** | Network command | Test suite |
| Blocked | no result | no High | **High finding** | passed | Second review | Test suite |
| Blocked | no result | no High | **High finding** | **failed** | Network command, Second review | Test suite |
| Blocked | no result | no High | **High finding** | cut off | Second review | Network command, Test suite |
| Blocked | no result | no High | given up | **failed** | Network command | Second review, Test suite |
| Blocked | no result | **High finding** | no High | passed | First review | Test suite |
| Blocked | no result | **High finding** | no High | **failed** | First review, Network command | Test suite |
| Blocked | no result | **High finding** | no High | cut off | First review | Network command, Test suite |
| Blocked | no result | **High finding** | **High finding** | passed | First review, Second review | Test suite |
| Blocked | no result | **High finding** | **High finding** | **failed** | First review, Network command, Second review | Test suite |
| Blocked | no result | **High finding** | **High finding** | cut off | First review, Second review | Network command, Test suite |
| Blocked | no result | **High finding** | given up | passed | First review | Second review, Test suite |
| Blocked | no result | **High finding** | given up | **failed** | First review, Network command | Second review, Test suite |
| Blocked | no result | **High finding** | given up | cut off | First review | Network command, Second review, Test suite |
| Blocked | no result | given up | no High | **failed** | Network command | First review, Test suite |
| Blocked | no result | given up | **High finding** | passed | Second review | First review, Test suite |
| Blocked | no result | given up | **High finding** | **failed** | Network command, Second review | First review, Test suite |
| Blocked | no result | given up | **High finding** | cut off | Second review | First review, Network command, Test suite |
| Blocked | no result | given up | given up | **failed** | Network command | First review, Second review, Test suite |
