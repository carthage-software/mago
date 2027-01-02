<?php

declare(strict_types=1);

function two_levels(): int
{
    $config = null;
    $config['db']['port'] = 3306;

    return $config['db']['port'];
}

/**
 * @param list<array{type: string, id: int}> $rows
 *
 * @return array<string, non-empty-list<int>>
 */
function grouped(array $rows): array
{
    $groups = null;
    foreach ($rows as $row) {
        $groups[$row['type']][] = $row['id'];
    }

    return $groups ?? [];
}

final class Cache
{
    /** @var array<string, array<string, int>>|null */
    private ?array $items = null;

    public function put(string $group, string $name): void
    {
        $this->items[$group][$name] = 1;
    }

    /** @return array<string, array<string, int>> */
    public function all(): array
    {
        return $this->items ?? [];
    }
}
