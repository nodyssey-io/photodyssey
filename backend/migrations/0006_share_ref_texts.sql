-- Whether guests also get the text and cover of the visible refs outside the shared one.
-- Off for the links that exist: such a text may have been written for oneself.
ALTER TABLE share_links ADD COLUMN include_ref_texts INTEGER NOT NULL DEFAULT 0;
