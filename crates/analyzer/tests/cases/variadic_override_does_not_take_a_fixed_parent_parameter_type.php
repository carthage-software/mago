<?php

declare(strict_types=1);

class VariadicOverrideMailer
{
    /**
     * @param non-empty-string $to
     * @param list<string> $lines
     */
    public function send(string $to, array $lines): void
    {
        echo $to . count($lines);
    }

    /**
     * @param-out string $a
     */
    public function read(int &$a, mixed &$b): void
    {
        $a = 'a';
        $b = 1;
    }
}

final class VariadicOverrideLoggingMailer extends VariadicOverrideMailer
{
    // @mago-expect analysis:incompatible-parameter-name
    #[Override]
    public function send(...$args): void
    {
        echo count($args);
    }

    // @mago-expect analysis:incompatible-parameter-name
    #[Override]
    public function read(&...$args): void
    {
        echo count($args);
    }
}

function variadic_override_does_not_take_a_fixed_parent_parameter_type(): void
{
    (new VariadicOverrideLoggingMailer())->send('a', ['b']);
}
