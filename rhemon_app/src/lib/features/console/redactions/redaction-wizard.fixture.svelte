<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ConsoleShell from '../ConsoleShell.svelte';
	import RedactionWizard from './RedactionWizard.svelte';

	interface Props {
		articleId?: string;
	}

	let { articleId }: Props = $props();
</script>

<ConsoleShell>
	<RedactionWizard {articleId} />
</ConsoleShell>
