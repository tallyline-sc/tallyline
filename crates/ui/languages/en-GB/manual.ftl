# Manual Report editor. Title for entering a Report without a screenshot.
manual-title = Manual Report

# Manual Report editor. Introduces the required context and local storage.
manual-instructions = Choose the environment, side and terminal. Drafts are saved locally.

# Manual Report editor. Keyboard hint for committing fields and choosing status.
manual-edit_help = Tab or Enter saves a field. Use the displayed number keys for status.

# Manual Report editor. Opens the setup for a fresh local Draft.
manual-new = New Draft

# Manual Report editor. $report is the local number and $context identifies the channel, side and terminal.
manual-resume = Resume Draft { $report } · { $context }

# Manual Report editor. Label above the active game channel.
manual-environment = Game environment

# Manual Report editor. Explains why the terminal list is empty before a channel is chosen.
manual-choose_environment = Choose a game environment to see its terminals.

# Manual Report editor. Heading for the editable context of the current Report.
manual-context = Report details

# Manual Report editor. Directs users to the reference browser when context choices depend on missing data.
manual-context_requires_references = Some options need terminal data. Open Reference data and choose Refresh reference data.

# Manual Report editor. Label for the buy or sell choice.
manual-side = Side

# Manual Report editor. Selects the buy side of the terminal.
manual-buy = Buy

# Manual Report editor. Selects the sell side of the terminal.
manual-sell = Sell

# Manual Report editor. Terminal picker sorted by recent use.
manual-terminal = Select a terminal · recent terminals first

# Manual Report editor. Recovery for an empty terminal search.
manual-no_matches = No matches. Change the terminal name or location.

# Manual Report editor. Filters terminals by star system or location.
manual-location_filter = Filter by system or location

# Manual Report editor. Creates the local Draft with the selected context.
manual-create = Create Draft

# Manual Report editor. Time label for a manually entered observation. Keep UTC.
manual-observed = Manual observation · UTC

# Manual Report editor. Optional signed affinity value for the faction at this terminal.
manual-affinity = Faction affinity (optional, -100 to 100)

# Manual Report editor. Changing terminal clears affinity. Changing side or environment preserves it.
manual-affinity_help = Enter your affinity with the terminal's faction only if known. Changing terminal clears this field; side and environment changes keep it.

# Manual Report editor. Adds the selected commodity to the current Draft.
manual-add = Add commodity

# Manual Report editor. Searches the known commodity list for a row to add.
manual-add_search = Add commodity from vocabulary

# Manual Report editor. No commodity matches the current filter.
manual-commodity_no_matches = No matching commodities. Try another name or code.

# Manual Report editor. All results were already added. Distinguish this from no matches.
manual-commodity_in_draft = All matching commodities are already in this Draft.

# Manual Report editor. Identifies the existing UEX value beside the observation.
manual-reference = UEX reference

# Manual report. $commodity is the UEX ID of the row whose optional size field is omitted.
manual-sizes_omitted = Container sizes for commodity { $commodity } · Not sent – manual entry

# Manual report. $commodity is the UEX ID, $source identifies the reference,
# $sizes lists container capacities and $age gives the reference age at the last update.
manual-sizes_reference = Sizes for commodity { $commodity } · { $source } · { $sizes } SCU · { $age }

# Manual Report editor. No value is available for comparison.
manual-no_reference = No reference value

# Manual report. UEX has no row for taking over price, stock or status. A local size reference may still exist.
manual-no_uex_reference = No UEX reference

# Manual Report editor. $commodity is the UEX ID of the row that receives the reference values.
manual-takeover_commodity = Take over UEX values for commodity { $commodity }

# Manual Report editor. Label prefix followed by a commodity identifier and unit.
manual-price_for = Price per SCU for commodity

# Manual Report editor. Quantity label prefix followed by a commodity identifier.
manual-scu_for = SCU for commodity

# Manual Report editor. Trading status label prefix followed by a commodity identifier.
manual-status_for = Status code for commodity

# Manual price input. $commodity is the numeric commodity identifier.
manual-invalid_price = Invalid price for commodity { $commodity }. Enter an amount greater than zero.

# Manual stock input. $commodity is the numeric commodity identifier.
manual-invalid_stock = Invalid quantity for commodity { $commodity }. Enter zero or a positive number of SCU.

# Manual trading status. $commodity is the numeric commodity identifier.
manual-invalid_status = Invalid status for commodity { $commodity }. Enter a listed code or clear the field.

# No status list for the selected trade side. $commodity is the numeric commodity identifier.
manual-status_unavailable = No status codes are available for commodity { $commodity } on this side. Refresh reference data or clear the field.

# Manual faction affinity is optional and accepts whole numbers only.
manual-invalid_affinity = Enter a whole number from -100 to 100 for faction affinity or clear the field.

# Manual Report editor. Validation rules for traded prices and optional faction affinity.
manual-invalid = Enter valid numbers. A traded price must be positive; faction affinity must be an integer from -100 to 100.

# Manual Report editor. Indicates that a local Draft operation is in progress.
manual-working = Working on this Draft...
