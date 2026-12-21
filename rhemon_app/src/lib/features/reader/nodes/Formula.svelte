<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { FormulaNode } from '#lib/features/documents/types.ts';
	import type { NodeProps } from '../context.ts';
	import Frame from '../Frame.svelte';

	let { id, node, context }: NodeProps<FormulaNode> = $props();
</script>

<Frame {id} {node} {context} kind="block">
	<figure class="formula"><code>{node.tex}</code></figure>
</Frame>
