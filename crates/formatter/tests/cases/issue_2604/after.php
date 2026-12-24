<?php

function flat(?string $id, bool $all): string
{
    $label = empty($id) ? '' : <<<SQL
        AND id = 1
          AND active = 1
        SQL;

    $label = $all ? 'WHERE 1 ' . <<<SQL
        AND id = {$id}
        SQL : '';

    $label = matches(<<<SQL
        AND id = 1
        SQL) ? <<<SQL
        AND id = 2
        SQL : '';

    $label = $all ? <<<SQL
        AND id = 1
        SQL : <<<'SQL'
        AND id = 2
        SQL;

    $label = $all ? '' : ($id ? 'x' : <<<SQL
        AND id = 1
        SQL);

    query($all ? '' : trim(<<<SQL
        AND id = 1
        SQL));

    $handler = $all ? null : new class {
        public int $id = 1;
    };

    return $all ? '' : 'WHERE 1 ' . <<<'SQL'
        AND id = 1
        SQL;
}

function broken(?string $id): string
{
    return $id === null
        ? 'a first branch that is long enough to push the whole ternary past the print width of the formatter'
        : <<<SQL
            AND id = 1
            SQL;
}

function chain_after_heredoc(bool $all): void
{
    $label = $all ? <<<SQL
        AND id = 1
        SQL : $this->alpha_long_property_name
        . $this->bravo_long_property_name
        . $this->charlie_long_property_name
        . $this->delta;

    $label = $all ? <<<SQL
        AND id = 1
        SQL : $this->alpha_long_property_name
        . $this->bravo_long_property_name
        . $this->charlie_long_property_name
        . $this->delta;

    $label = matches(<<<SQL
        AND id = 1
        SQL) ? $this->alpha_long_property_name
        . $this->bravo_long_property_name
        . $this->charlie_long_property_name
        . $this->delta : 1;
}

function label_left_of_the_body(): void
{
    $sql = <<<SQL
            SELECT 1
        SQL;
}
