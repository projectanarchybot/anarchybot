/** A file of passwords as a browser writes it, with a bank among them. */
export const PASSWORDS = {
  name: 'senhas.csv',
  mimeType: 'text/csv',
  buffer: Buffer.from(
    [
      'name,url,username,password,note',
      'mercado,https://mercadoexemplo.com/entrar,marina,uma,',
      'luz,https://luz.exemplo.com/,marina,duas,',
      'banco,https://banco.exemplo.com/,marina,tres,',
      'escola,https://escola.exemplo.com/,marina,"quatro,""cinco""",',
    ].join('\r\n'),
  ),
}
