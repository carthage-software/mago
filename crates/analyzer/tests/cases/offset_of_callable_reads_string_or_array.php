<?php

declare(strict_types=1);

function offset_of_callable_label(callable $handler): string
{
    // @mago-expect analysis:possibly-invalid-array-access
    return 'handler ' . $handler[1];
}

function offset_of_callable_in_isset(callable $handler): bool
{
    return isset($handler[1]);
}
