<?php

final class Article
{
    #[Command(
        name: 'cache:clear',
        description: <<<'TEXT'
            Clears the cache of one application.
            TEXT,
        help: 'Clears the cache of one application, removing every stored entry, including the compiled templates',
        aliases: ['cache:flush', 'cc'],
    )]
    public function clear(): void {}

    #[Field(
        name: 'author',
        description: <<<END
            The author of this article.
            END,
        type: AuthorType::class,
    )]
    public function author(): void {}

    #[Field(name: 'author', type: AuthorType::class, description: <<<END
        A heredoc as the last argument keeps hugging.
        END)]
    public function last(): void {}
}

$message = sprintf(
    <<<MESSAGE
        Command "%s" returned exit code %d.
        MESSAGE,
    $command,
    $code,
    str_replace(PHP_EOL, PHP_EOL . '    ', $stdout),
    str_replace(PHP_EOL, PHP_EOL . '    ', $stderr),
);

self::assertSame(
    <<<'PHP'
        <?php

        echo 'sample';
        PHP,
    $this->read($file),
);

$value = foo(
    $a,
    <<<TEXT
        In the middle, between parentheses.
        TEXT,
    $b,
);

$exception = new RuntimeException(
    <<<TEXT
        Something went wrong.
        TEXT,
    500,
);

$only = trim(<<<TEXT
    The only argument keeps hugging.
    TEXT);

$last = str_replace('a', 'b', <<<TEXT
    The last argument keeps hugging.
    TEXT);
