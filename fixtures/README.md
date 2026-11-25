# Acceptance fixtures

The suite generates minimal Java 25 archives in a temporary Prism layout. The hierarchy mirrors the Graveyard/Aerial Hell conflict. No game or redistributed mod JARs are committed. A separate optional input lets the suite check the real Graveyard and Aerial Hell archives as data.

The required-member regression fixture supplies two snapshots because the pinned Uika CLI is old-relative. The suite also checks missing mandatory Fabric entrypoint classes and explicitly named default-adapter members directly through mcpreflight.
