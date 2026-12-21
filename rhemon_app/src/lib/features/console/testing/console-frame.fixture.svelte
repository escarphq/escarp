<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" generics="ContentProps extends Record<string, unknown>">
	import type { Component } from 'svelte';
	import ConsoleShell from '../ConsoleShell.svelte';

	interface Props {
		Content: Component<ContentProps>;
		contentProps: ContentProps;
	}

	let { Content, contentProps }: Props = $props();
</script>

<ConsoleShell>
	<Content {...contentProps} />
</ConsoleShell>
