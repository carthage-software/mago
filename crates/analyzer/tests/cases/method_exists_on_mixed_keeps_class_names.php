<?php

declare(strict_types=1);

function method_exists_on_mixed(mixed $m): string
{
    /** @mago-expect analysis:mixed-argument */
    if (method_exists($m, 'format')) {
        if (is_string($m)) {
            return $m;
        }

        return 'object';
    }

    return 'none';
}
