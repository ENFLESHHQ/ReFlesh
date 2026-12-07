# ReFlesh

Console de régie et de projection pour spectacles vivants : conférences,
cérémonies, festivals. Un seul déroulé, un seul écran, un seul bouton
« à l'antenne ».

ReFlesh est né de deux ratés observés en direct : une vidéo de participant
introuvable, et une affiche « surprise » projetée trop tôt. Le produit existe
pour rendre ces erreurs structurellement impossibles : aucun cue oublié,
aucune surprise grillée.

## État

**Phase 1** : domaine, moteur d'état du show, store portable et CLI — terminée.
**Phase 2A** : fenêtre opérateur, prévisu/programme, sortie écran et rendu
image `contain` — terminée, en attente de répétition sur un vrai projecteur.
Vidéo, PDF, PowerPoint et transitions arrivent ensuite.

## Démarrage rapide

```bash
cargo run -p reflesh-cli -- new demo/Conf.reflesh --name "Conférence"
cargo run -p reflesh-cli -- add-instance demo/Conf.reflesh --name "Ouverture" --kind opening
cargo run -p reflesh-cli -- add-cue demo/Conf.reflesh --instance <uuid> --name "Bienvenue"
cargo run -p reflesh-cli -- add-asset demo/Conf.reflesh --file chemin/vers/video.mp4
cargo run -p reflesh-cli -- info demo/Conf.reflesh
cargo run -p reflesh-cli -- validate demo/Conf.reflesh
```

### Lancer la régie

```bash
cargo run -p reflesh-app -- --project demo/Conf.reflesh
cargo run -p reflesh-app -- --list-monitors
cargo run -p reflesh-app -- --project demo/Conf.reflesh --output-monitor 1
```

Sans `--output-monitor`, la sortie s'ouvre dans une fenêtre 960×540. Avec un
index valide, elle s'ouvre en plein écran sur cet écran. Si l'index n'existe
pas, ReFlesh reste en fenêtre et affiche un avertissement : il ne recouvre
jamais l'écran de l'opérateur par erreur.

Un projet est un dossier portable :

```
Conf.reflesh/
├─ project.json
├─ assets/
├─ cache/
├─ backups/
└─ logs/
```

## Structure du dépôt

```
apps/reflesh/          binaire desktop (placeholder, Phase 3)
crates/reflesh-core/   domaine, état du show, commandes
crates/reflesh-store/  projet, manifeste, sauvegardes, assets
crates/reflesh-cli/    CLI (binaire `reflesh`)
docs/adr/              décisions d'architecture
docs/plans/            plan directeur et plans d'implémentation
```

## Qualité

```bash
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

## Plans

- [Plan directeur](docs/plans/2026-12-07-reflesh-roadmap.md)
- [Phase 0/1 — fondations](docs/plans/2026-12-07-reflesh-phase-1-foundations.md)

## Licence

MIT OR Apache-2.0, au choix. Voir `LICENSE-MIT`, `LICENSE-APACHE` et `NOTICE`.
