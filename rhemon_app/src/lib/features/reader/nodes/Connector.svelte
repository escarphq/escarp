<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ConnectorNode } from '#lib/features/documents/types.ts';
	import type { NodeProps } from '../context.ts';

	let { node }: NodeProps<ConnectorNode> = $props();
</script>

{#if node.alt}
	<p class="visually-hidden">{node.alt}</p>
{/if}
