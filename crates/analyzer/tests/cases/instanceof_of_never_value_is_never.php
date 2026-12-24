<?php

declare(strict_types=1);

function instanceof_of_never_value_is_never(int $value): void
{
    // @mago-expect analysis:impossible-type-comparison,impossible-condition
    if (is_array($value)) {
        if ($value instanceof DateTimeImmutable) {
            echo 'never reached';
        }
    }
}
