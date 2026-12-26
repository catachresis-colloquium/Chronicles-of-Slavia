# SPDX-License-Identifier: AGPL-3.0-or-later
# Compares two ordered traces without implementing any simulation rules.
defmodule Compare do
  defp read!(path) do
    raw = File.read!(path)
    unless String.valid?(raw) and String.ends_with?(raw, "\n") and
             not String.contains?(raw, ["\r", "\0"]) do
      raise "#{path}: expected UTF-8 with a final LF"
    end

    [header | lines] = raw |> String.split("\n") |> Enum.drop(-1)
    columns = String.split(header, "|")

    unless match?(["case", "step", _ | _], columns) and
             Enum.uniq(columns) == columns and Enum.all?(columns, &(&1 != "")) do
      raise "#{path}: malformed header"
    end

    if lines == [], do: raise("#{path}: empty trace")

    rows = Enum.map(Enum.with_index(lines, 2), fn {line, i} ->
      cells = String.split(line, "|")
      if length(cells) != length(columns) or Enum.any?(cells, &(String.trim(&1) == "")) do
        raise "#{path}: malformed row at line #{i}"
      end
      cells
    end)

    if Enum.uniq_by(rows, &Enum.take(&1, 2)) != rows, do: raise("#{path}: duplicate case/step")
    {columns, rows}
  end

  def run(expected, actual) do
    {columns, reference} = read!(expected)
    {other, candidate} = read!(actual)
    if columns != other, do: raise("Column names or order differ")
    check(reference, candidate, columns)
    IO.puts("Matched #{length(reference)} observations")
  end

  defp check([], [], _), do: :ok
  defp check([[scenario, step | _] | _], [], _), do: raise("Missing #{scenario}/#{step}")
  defp check([], [[scenario, step | _] | _], _), do: raise("Unexpected #{scenario}/#{step}")
  defp check([row | left], [row | right], cols), do: check(left, right, cols)

  defp check([[scenario, step | _] = row | _], [actual | _], cols) do
    {column, want, got} = Enum.zip([cols, row, actual]) |> Enum.find(fn {_, x, y} -> x != y end)
    raise "#{scenario}/#{step} #{column}: expected #{inspect(want)}, got #{inspect(got)}"
  end
end

try do
  case System.argv() do
    [expected, actual] -> Compare.run(expected, actual)
    _ -> raise "Usage: elixir compare.exs EXPECTED.psv ACTUAL.psv"
  end
rescue
  error ->
    IO.puts(:stderr, Exception.message(error))
    System.halt(1)
end
