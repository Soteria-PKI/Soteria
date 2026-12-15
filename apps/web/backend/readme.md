# Soteria (backend)

Ce projet comporte le code pour le backend de la composante web de Soteria : une API Rust (Axum + sqlx) sur PostgreSQL.

- L'application de bureau y envoie les demandes de rendez-vous (`/api/desktop`, avec l'en-tête `X-Api-Key`).
- Les clients réservent eux-mêmes, suivent leur demande et l'annulent depuis les pages publiques du portail (`/api/public`, sans connexion ; le suivi demande le numéro et le courriel).
- Le personnel les approuve ou les refuse depuis le portail web (`/api/appointments`, avec une session).
- Les administrateurs gèrent les comptes du personnel (`/api/staff`) et les services (`/api/services`).

## Démarrer

1. Copier `.env.example` vers `.env` à la racine du dépôt et le remplir.
2. Lancer la base de données : `docker compose up -d`.
3. Créer le premier administrateur : `moon run web-backend:create-admin -- <nom d'utilisateur>`.
4. Lancer l'API : `moon run web-backend:dev` (les migrations de `migrations/` s'appliquent au démarrage).

## Tests

`moon run web-backend:test` utilise `DATABASE_URL` : chaque test crée sa propre base de données. Les tests écrivent aussi les types TypeScript de l'API dans `apps/web/frontend/src/lib/types/`.
