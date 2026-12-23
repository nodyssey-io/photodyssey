CREATE TABLE accounts (
    identifier        TEXT NOT NULL PRIMARY KEY,
    username          TEXT NOT NULL,
    -- Lower-cased by the application: SQLite only ignores the case of ASCII letters.
    username_key      TEXT NOT NULL UNIQUE,
    display_name      TEXT NOT NULL,
    language          TEXT,
    regional_format   TEXT,
    first_day_of_week TEXT,
    created_at        INTEGER NOT NULL
) STRICT;

CREATE TABLE account_identities (
    provider           TEXT NOT NULL,
    subject            TEXT NOT NULL,
    account_identifier TEXT NOT NULL REFERENCES accounts (identifier) ON DELETE CASCADE,
    -- Only used by the password provider.
    password_hash      TEXT,
    PRIMARY KEY (provider, subject)
) STRICT;

CREATE INDEX account_identities_account ON account_identities (account_identifier);

CREATE TABLE sessions (
    token_hash         BLOB NOT NULL PRIMARY KEY,
    account_identifier TEXT NOT NULL REFERENCES accounts (identifier) ON DELETE CASCADE,
    created_at         INTEGER NOT NULL,
    expires_at         INTEGER NOT NULL
) STRICT;

CREATE INDEX sessions_account ON sessions (account_identifier);
