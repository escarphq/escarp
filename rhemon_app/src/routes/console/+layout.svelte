<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ConsoleShell from '#lib/features/console/ConsoleShell.svelte';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();
</script>

<ConsoleShell {children} />
