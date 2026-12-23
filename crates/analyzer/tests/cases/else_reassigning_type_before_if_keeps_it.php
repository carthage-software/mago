<?php

declare(strict_types=1);

function else_reassigning_type_before_if_maybe(): ?string
{
    return rand(0, 1) ? 'a' : null;
}

function else_reassigning_type_before_if_keeps_it(): void
{
    $value = else_reassigning_type_before_if_maybe();
    if ($value === null) {
        $value = 1;
    } else {
        $value = else_reassigning_type_before_if_maybe();
    }

    if ($value === null) {
        echo 'null';
    }
}
