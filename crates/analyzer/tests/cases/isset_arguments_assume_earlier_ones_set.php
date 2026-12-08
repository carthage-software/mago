<?php

declare(strict_types=1);

/**
 * @param array<int, string> $values
 */
function isset_arguments_offset(array $values, ?int $key): string
{
    if (isset($key, $values[$key])) {
        return $values[$key];
    }

    return '';
}

final class IssetArgumentsHolder
{
    public ?int $index = null;

    /** @var array<int, string> */
    public array $names = [];

    public function name(): string
    {
        return isset($this->index, $this->names[$this->index]) ? $this->names[$this->index] : '';
    }
}

/**
 * @param array<string, array<string, int>> $matrix
 */
function isset_arguments_nested(array $matrix, ?string $row, ?string $column): int
{
    return isset($row, $column, $matrix[$row][$column]) ? $matrix[$row][$column] : 0;
}

function isset_arguments_restore(?int $value): ?int
{
    // @mago-expect analysis:redundant-isset-check
    $known = isset($value, $value);

    return $known ? $value : null;
}
