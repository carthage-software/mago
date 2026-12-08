<?php

declare(strict_types=1);

final class Connection extends mysqli
{
    public function quote_string(int $value): int
    {
        return $value;
    }

    // @mago-expect analysis:incompatible-parameter-type
    public function real_escape_string(int $value): int
    {
        return $value;
    }
}
