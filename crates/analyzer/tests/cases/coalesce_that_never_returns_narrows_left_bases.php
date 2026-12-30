<?php

declare(strict_types=1);

final class CoalesceThatNeverReturnsNarrowsLeftBasesNode
{
    public int $size = 1;

    public null|self $next = null;

    public function limit(): null|int
    {
        return rand(0, 1) ? $this->size : null;
    }

    public function next(): null|self
    {
        return $this->next;
    }
}

/**
 * @throws RuntimeException
 */
function coalesce_that_never_returns_narrows_left_bases(null|CoalesceThatNeverReturnsNarrowsLeftBasesNode $node): int
{
    $limit = $node?->limit() ?? throw new RuntimeException();

    return $node->size + $limit;
}

/**
 * @throws RuntimeException
 */
function coalesce_that_never_returns_narrows_property_chain(null|CoalesceThatNeverReturnsNarrowsLeftBasesNode $node): int
{
    $node?->next->size ?? throw new RuntimeException();

    return $node->next->size;
}

function coalesce_that_returns_keeps_left_bases(null|CoalesceThatNeverReturnsNarrowsLeftBasesNode $node): int
{
    $limit = $node?->limit() ?? 1;

    // @mago-expect analysis:possibly-null-property-access,possibly-null-operand
    return $node->size + $limit;
}
