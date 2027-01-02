<?php

declare(strict_types=1);

/** @param array{a: list<string>, b: list<string>} $rows */
function item_of_a_shape(array $rows): void
{
    foreach ($rows['a'] as &$row) {
        $rows['b'] = [];
        $row = 1;
    }
    unset($row);

    \Mago\confirm($rows['a'], 'list<int(1)>');
}

/** @param array<int, list<array{price: int}>> $orders */
function item_under_a_variable_key(array $orders, int $id): int
{
    if (!isset($orders[$id])) {
        return 0;
    }

    foreach ($orders[$id] as &$item) {
        $item['total'] = $item['price'] * 2;
    }
    unset($item);

    $sum = 0;
    foreach ($orders[$id] as $item) {
        $sum += $item['total'];
    }

    return $sum;
}

/**
 * @param list<array{items: list<array{price: int}>}> $orders
 *
 * @return list<array{items: list<array{price: int, total: int}>}>
 */
function nested_loops(array $orders): array
{
    foreach ($orders as &$order) {
        foreach ($order['items'] as &$item) {
            $item['total'] = $item['price'] * 2;
        }
        unset($item);
    }
    unset($order);

    return $orders;
}

/** @param array<string, string> $rows */
function known_item_is_forgotten(array $rows, string $key): void
{
    if (!isset($rows[$key])) {
        return;
    }

    foreach ($rows as &$row) {
        $row = 1;
    }
    unset($row);

    \Mago\confirm($rows[$key], 'int(1)');
}

/** @param list<string> $params */
function mixed_value(array $params): string
{
    foreach ($params as &$param) {
        // @mago-expect analysis:mixed-assignment
        $param = json_decode($param, true);
    }
    unset($param);

    // @mago-expect analysis:mixed-assignment
    foreach ($params as $param) {
        if (is_array($param)) {
            return 'array';
        }
    }

    return 'scalar';
}
