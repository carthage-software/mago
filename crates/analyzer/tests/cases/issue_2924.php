<?php

declare(strict_types=1);

final class Issue2924
{
    /** @var 'NONE'|'MSSQL' */
    private string $compatibility = 'NONE';

    /** @param 'NONE'|'MSSQL' $compatibility */
    public function __construct(string $compatibility)
    {
        $this->compatibility = $compatibility;
    }

    public function callInIf(string $query): string
    {
        if ($this->compatibility === 'MSSQL') {
            $query = $this->other($query);
        }

        if ($this->compatibility === 'MSSQL') {
            $query .= 'x';
        }

        return $query;
    }

    public function callInElse(string $query): string
    {
        if ($this->compatibility === 'MSSQL') {
            $query .= 'y';
        } else {
            $query = $this->other($query);
        }

        if ($this->compatibility === 'NONE') {
            $query .= 'x';
        }

        return $query;
    }

    public function callInLeavingBranch(string $query): string
    {
        if ($this->compatibility === 'MSSQL') {
            return $this->other($query);
        }

        // @mago-expect analysis:docblock-type-contradiction,redundant-condition-given-docblock-type
        if ($this->compatibility === 'MSSQL') {
            $query .= 'x';
        }

        return $query;
    }

    private function other(string $query): string
    {
        return $query . 'z';
    }
}
