<?php

declare(strict_types=1);

final class Row { public string $type = ''; }

/**
 * @param list<string> $keys
 * @return array<string, int>
 */
function a(array $keys): array {
    $counts = [];
    foreach ($keys as $k) {
        if (array_key_exists($k, $counts)) {
            $counts[$k] += 1;
        } else {
            $counts[$k] = 1;
        }
    }
    return $counts;
}

/**
 * @param list<string> $keys
 * @return array<string, int>
 */
function b(array $keys): array {
    $counts = [];
    foreach ($keys as $k) {
        if (isset($counts[$k])) {
            $counts[$k] = $counts[$k] + 1;
        } else {
            $counts[$k] = 1;
        }
    }
    return $counts;
}

/**
 * @param list<Row> $rows
 * @return array<string, int>
 */
function c(array $rows): array {
    $counts = [];
    foreach ($rows as $row) {
        if (isset($counts[$row->type])) {
            ++$counts[$row->type];
        } else {
            $counts[$row->type] = 1;
        }
    }
    return $counts;
}

/**
 * @param list<string> $keys
 * @return array<string, int>
 */
function d(array $keys): array {
    $counts = [];
    foreach ($keys as $k) {
        if (isset($counts[$k])) {
            $counts[$k]--;
        } else {
            $counts[$k] = 1;
        }
    }
    return $counts;
}

/**
 * @param list<string> $keys
 */
function e(array $keys): void {
    $counts = [];
    foreach ($keys as $k) {
        if (isset($counts[$k])) {
            $counts[$k]++;
        } else {
            $counts[$k] = 1;
        }
    }
}
