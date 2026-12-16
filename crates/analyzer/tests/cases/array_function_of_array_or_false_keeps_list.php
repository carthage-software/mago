<?php

/**
 * @param list<string>|false $lines
 *
 * @return list<string>
 */
function reversed_list(array|false $lines): array
{
    // @mago-expect analysis:possibly-false-argument
    return array_reverse($lines);
}

/**
 * @param list<int>|false $lines
 *
 * @return list{int, int, ...<int>}
 */
function padded_list(array|false $lines): array
{
    // @mago-expect analysis:possibly-false-argument
    return array_pad($lines, 2, 0);
}
