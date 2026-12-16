-- A burner picked from the list of common burners (data/reference/stove-fuels.json devices) runs at one of
-- its settings: Low, Medium, High (author, 2026-12-08: "Lets go with what you said"; nobody types a burn rate).
ALTER TABLE household_stove ADD COLUMN setting TEXT;
