<?php

declare(strict_types=1);

final class NullsafeOffsetReceiverNode
{
    public null|NullsafeOffsetReceiverNode $child = null;

    public function next(mixed $value = null): null|self
    {
        return $this;
    }
}

/**
 * @param array{node: null|NullsafeOffsetReceiverNode} $items
 */
function nullsafe_call_on_offset_receiver(array $items): void
{
    $items['node']?->next($items['node']->child);
}
