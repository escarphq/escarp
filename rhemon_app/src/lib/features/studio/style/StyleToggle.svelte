<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Minus from '@lucide/svelte/icons/minus';
	import Plus from '@lucide/svelte/icons/plus';
	import { toInlineLabel } from '../inline-label.ts';
	import IconButton from '../ui/IconButton.svelte';

	interface Props {
		title: string;
		present: boolean;
		onadd: () => void;
		onremove: () => void;
	}

	let { title, present, onadd, onremove }: Props = $props();
</script>

<IconButton
	icon={present ? Minus : Plus}
	label={present
		? m.studio_paint_remove({ title: toInlineLabel(title) })
		: m.studio_paint_add({ title: toInlineLabel(title) })}
	size="sm"
	onclick={() => (present ? onremove() : onadd())}
/>
