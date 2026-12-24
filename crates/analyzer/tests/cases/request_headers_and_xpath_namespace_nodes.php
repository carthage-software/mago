<?php

declare(strict_types=1);

function header_count(): int
{
    return count(getallheaders()) + count(apache_request_headers());
}

function sum_node_values(DOMXPath $xpath, string $query): float
{
    $nodes = $xpath->query($query);
    if ($nodes === false) {
        return 0.0;
    }

    $total = 0.0;
    foreach ($nodes as $node) {
        if (!$node instanceof DOMNode) {
            continue;
        }

        $total += (float) $node->nodeValue;
    }

    return $total;
}
