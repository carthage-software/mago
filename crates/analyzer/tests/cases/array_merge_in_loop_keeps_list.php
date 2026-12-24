<?php

/**
 * @param list<int> $ns
 *
 * @return list<int>
 */
function reversed(array $ns): array
{
    $k = [];
    foreach ($ns as $n) {
        $k = array_merge($k, [$n]);
        if (count($k) > 2) {
            $k = array_reverse($k);
        }
    }

    return $k;
}

/**
 * @param list<int> $ns
 *
 * @return list<int>
 */
function spliced(array $ns): array
{
    $k = [];
    foreach ($ns as $n) {
        $k = array_merge($k, [$n]);
        if (count($k) > 2) {
            $k = array_splice($k, 0, 2);
        }
    }

    return $k;
}

/**
 * @param list<int> $ns
 *
 * @return list<int>
 */
function reset_to_pair(array $ns): array
{
    $k = [];
    foreach ($ns as $n) {
        $k = array_merge($k, [$n]);
        if (count($k) > 2) {
            $k = [1, 2];
        }
    }

    return $k;
}
