<?php

declare(strict_types=1);

final class EmptyNullsafeItem
{
    /**
     * @var list<string>
     */
    public array $names = [];
}

/**
 * @return non-empty-list<string>
 */
function empty_nullsafe_property(null|EmptyNullsafeItem $item): array
{
    if (empty($item?->names)) {
        return ['x'];
    }

    return $item->names;
}
