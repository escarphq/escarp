<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import ConsolePanel from '../ConsolePanel.svelte';
</script>

<ConsolePanel title={m.console_reports_title()} description={m.console_reports_description()}>
	<p role="status">{m.console_access_loading()}</p>
</ConsolePanel>
