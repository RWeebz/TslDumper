# Git hooks

Enable the repository hooks after cloning:

```sh
git config core.hooksPath .githooks
```

The pre-commit hook rejects unformatted Rust code and treats every Clippy
warning as an error.
