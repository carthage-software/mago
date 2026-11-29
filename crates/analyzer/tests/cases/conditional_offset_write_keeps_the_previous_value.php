<?php

declare(strict_types=1);

final class ConditionalOffsetWriteNode
{
    public function next(mixed $value = null): null|self
    {
        return $this;
    }
}

/**
 * @param array<string, int> $values
 */
function conditional_offset_write_coalesce(null|int $n, array $values, string $key): string
{
    $n ?? ($values[$key] = 7);

    return $values[$key] === 5 ? 'kept' : 'other';
}

/**
 * @param array<string, int> $values
 */
function conditional_offset_write_nullsafe(null|ConditionalOffsetWriteNode $node, array $values, string $key): string
{
    $node?->next($values[$key] = 7);

    return $values[$key] === 5 ? 'kept' : 'other';
}

/**
 * @param array<string, int> $values
 */
function conditional_offset_write_and(bool $flag, array $values, string $key): string
{
    $flag && ($values[$key] = 7);

    return $values[$key] === 5 ? 'kept' : 'other';
}
