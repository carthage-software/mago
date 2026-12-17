<?php

declare(strict_types=1);

class NotEmptyHolder
{
    public string $declared = '';
}

function not_empty_then_write(NotEmptyHolder $holder): void
{
    if (!empty($holder->undeclared)) {
        $holder->undeclared = 'x';
    }
}

function empty_then_write(NotEmptyHolder $holder): void
{
    if (empty($holder->undeclared)) {
        $holder->undeclared = 'x'; // @mago-expect analysis:non-existent-property
    }
}
