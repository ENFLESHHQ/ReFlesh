# Contribuer à ReFlesh

## Méthode

- Une branche par fonctionnalité.
- TDD : écrire le test, le regarder échouer, implémenter le minimum, le voir
  passer.
- Un commit par tâche, message conventionnel (`feat`, `fix`, `test`, `docs`,
  `chore`).
- Pas de `unsafe` : le workspace l'interdit.

## Avant chaque commit

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Règles de conception

- `reflesh-core` ne fait aucune E/S.
- Les chemins d'assets sont relatifs au projet, jamais absolus.
- Toute écriture du manifeste est atomique et sauvegardée.
- Un cue verrouillé ne peut jamais être pris sans déverrouillage explicite.
- Le direct ne dépend d'aucun service réseau.
