<?php

declare(strict_types=1);

/**
 * @param list<string> $names
 * @param list<string> $items
 */
function empty_check_keeps_set_array_key(array $names, array $items): void
{
    $result = [];
    foreach ($names as $name) {
        $result[$name] = [];
        $result[$name]['resources'] = [];
        foreach ($items as $item) {
            $result[$name]['resources'][] = $item;
        }

        if (!empty($result[$name]['resources'])) {
            array_unshift($result[$name]['resources'], 'root');
        }

        $result[$name]['resources'] = array_values(array_unique($result[$name]['resources']));
    }
}

/**
 * @param array<string, array{resources: list<string>}> $result
 *
 * @return list<string>
 */
function empty_check_keeps_read_array_key(array $result, string $name): array
{
    if (!empty($result[$name]['resources'])) {
        array_unshift($result[$name]['resources'], 'root');
    }

    return array_values(array_unique($result[$name]['resources']));
}
