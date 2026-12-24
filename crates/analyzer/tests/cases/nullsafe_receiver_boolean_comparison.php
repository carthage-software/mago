<?php

declare(strict_types=1);

final class NullsafeComparisonNode
{
    public int $value = 1;
    public null|NullsafeComparisonNode $next = null;

    public function next(): null|NullsafeComparisonNode
    {
        return $this->next;
    }
}

function nullsafe_empty_compared_to_false(null|NullsafeComparisonNode $node): int
{
    if (empty($node?->next()) === false) {
        return $node->value;
    }

    if (true !== empty($node?->next)) {
        return $node->value;
    }

    return 0;
}
